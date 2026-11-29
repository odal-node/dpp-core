//! Two-phase JAdES construction: derive the signing input, then assemble.
//!
//! # Why two phases
//!
//! The signer is somewhere else. A qualified seal is created by a device we do
//! not hold, reached over a network, and the only operation every provider
//! offers is *sign these bytes*. So construction has to split at exactly that
//! seam: everything before the signature, then everything after it.
//!
//! That shape is also what makes this testable without a provider. The tests
//! sign with a local Ed25519 key; a deployment signs with a QTSP; neither path
//! knows the difference, because the seam is the same.

use base64::Engine;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::error::JadesRestoreError;
use super::header::{EtsiUEncoding, JadesError, JadesHeader, JadesUnprotectedHeader};
use super::timestamp::{
    ArchiveTimestampAuthority, JadesArchiveTimestampError, JadesTimestampError, TimestampAuthority,
};
use super::validation::{JadesLongTermEvidence, JadesValidationError, JadesValidationValues};
use crate::jws::verifier::{parse_flattened_jws, parse_unique_json};

const B64: base64::engine::general_purpose::GeneralPurpose =
    base64::engine::general_purpose::URL_SAFE_NO_PAD;
const RFC_8785_CANONICALIZATION_URI: &str = "https://www.rfc-editor.org/rfc/rfc8785";

/// A JAdES signature awaiting its signature value.
///
/// Holds the two encoded segments and the exact bytes a signer must sign. The
/// segments are retained rather than recomputed so that what is assembled is
/// provably what was signed — recomputing invites a difference, and a
/// difference here is a signature over bytes nobody checked.
#[derive(Debug, Clone)]
pub struct PreparedJades {
    header_b64: String,
    payload_b64: String,
    signing_input: Vec<u8>,
}

impl PreparedJades {
    /// The bytes to sign: `BASE64URL(header) || '.' || BASE64URL(payload)`,
    /// per RFC 7515 clause 5.1 step 5.
    #[must_use]
    pub fn signing_input(&self) -> &[u8] {
        &self.signing_input
    }

    /// SHA-256 of the signing input, for a provider whose API signs a digest
    /// rather than a document.
    ///
    /// This is the hand-off point that makes the provider replaceable: a
    /// "sign this hash" primitive is the one operation every remote signing
    /// service exposes, whereas "produce a JAdES" is a product feature only some
    /// of them sell.
    ///
    /// **The digest algorithm must match what `alg` announces.** This helper
    /// assumes SHA-256, which is right for `ES256`/`RS256`/`PS256` but wrong for
    /// an `alg` built on a different digest — and `EdDSA` over Ed25519 hashes
    /// internally and wants the input itself, not a digest of it. Use
    /// [`Self::signing_input`] when in doubt; it is never wrong.
    #[must_use]
    pub fn signing_input_sha256(&self) -> [u8; 32] {
        Sha256::digest(&self.signing_input).into()
    }

    /// Attach a signature value and produce the compact JAdES.
    ///
    /// `signature` is the raw signature octets as the signing algorithm defines
    /// them — not base64, not DER-wrapped-then-base64. This encodes them.
    #[must_use]
    pub fn assemble(self, signature: &[u8]) -> JadesSignature {
        let signature_b64 = B64.encode(signature);
        JadesSignature {
            serialized: format!("{}.{}.{}", self.header_b64, self.payload_b64, signature_b64),
            protected_b64: self.header_b64,
            payload_b64: self.payload_b64,
            signature_b64,
            unprotected_header: None,
            level: JadesSignatureLevel::Basic,
        }
    }

    /// Attach a signature value and produce flattened JWS JSON Serialization
    /// with the supplied ETSI unsigned components.
    ///
    /// The unprotected JWS header carries the components in ETSI's `etsiU`
    /// array. The same model can carry B-LT and B-LTA components in addition
    /// to the B-T signature time-stamp.
    ///
    /// # Errors
    ///
    /// Returns the JSON serialization error if the flattened JWS could not be
    /// serialized.
    pub fn assemble_with_unprotected_header(
        self,
        signature: &[u8],
        unprotected_header: JadesUnprotectedHeader,
    ) -> Result<JadesSignature, serde_json::Error> {
        JadesSignature::from_flattened(
            self.header_b64,
            self.payload_b64,
            B64.encode(signature),
            unprotected_header,
            JadesSignatureLevel::Custom,
        )
    }

    /// Obtain an RFC 3161 time-stamp token for the signature and produce a
    /// JAdES-B-T signature.
    ///
    /// The port receives the ASCII bytes of the base64url-encoded JWS
    /// Signature Value, which ETSI TS 119 182-1 clause 5.3.4 defines as the
    /// time-stamp message-imprint input. It returns the DER-encoded
    /// `TimeStampToken`; the resulting JAdES value uses base64 for that DER in
    /// `etsiU[0].sigTst.tstTokens[0].val`. `etsiU` entries use Base64url
    /// incorporation, which avoids relying on clear-JSON canonicalization in
    /// relying-party validators.
    ///
    /// This method does not perform I/O or validate the token. The port is
    /// responsible for validating the RFC 3161 response and returning a token
    /// whose message imprint matches the supplied value.
    ///
    /// # Errors
    ///
    /// Returns [`JadesTimestampError::Authority`] if the port fails,
    /// [`JadesTimestampError::EmptyToken`] if it returns no token, or
    /// [`JadesTimestampError::Serialization`] if the flattened JWS cannot be
    /// serialized.
    pub fn assemble_with_timestamp<T: TimestampAuthority + ?Sized>(
        self,
        signature: &[u8],
        authority: &T,
    ) -> Result<JadesSignature, JadesTimestampError<T::Error>> {
        self.assemble_with_timestamp_with_encoding(signature, authority, EtsiUEncoding::Base64Url)
    }

    /// Obtain an RFC 3161 time-stamp token and encode the `etsiU` component
    /// using the selected ETSI representation.
    ///
    /// Base64url incorporation is broadly interoperable. Clear-JSON
    /// incorporation is available when the relying parties support the
    /// canonicalization algorithm identified in `arcTst.canonAlg`.
    pub fn assemble_with_timestamp_with_encoding<T: TimestampAuthority + ?Sized>(
        self,
        signature: &[u8],
        authority: &T,
        encoding: EtsiUEncoding,
    ) -> Result<JadesSignature, JadesTimestampError<T::Error>> {
        let signature_value = B64.encode(signature);
        let token = authority
            .timestamp(signature_value.as_bytes())
            .map_err(JadesTimestampError::Authority)?;
        if token.is_empty() {
            return Err(JadesTimestampError::EmptyToken);
        }

        let unprotected_header = JadesUnprotectedHeader::new_with_encoding(
            "sigTst",
            json!({
                "tstTokens": [{
                    "val": base64::engine::general_purpose::STANDARD.encode(token)
                }]
            }),
            encoding,
        );
        JadesSignature::from_flattened(
            self.header_b64,
            self.payload_b64,
            signature_value,
            unprotected_header,
            JadesSignatureLevel::Timestamped,
        )
        .map_err(JadesTimestampError::Serialization)
    }
}

/// A complete JAdES signature in JWS serialization.
///
/// B-B signatures use compact serialization; signatures with an unprotected
/// JAdES header use flattened JSON serialization. **Whether the signature is a
/// qualified electronic seal depends on the certificate and device behind the
/// signature**, not on anything in this type — see the module documentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JadesSignature {
    serialized: String,
    protected_b64: String,
    payload_b64: String,
    signature_b64: String,
    unprotected_header: Option<JadesUnprotectedHeader>,
    level: JadesSignatureLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JadesSignatureLevel {
    Basic,
    Timestamped,
    LongTerm,
    Archived,
    Custom,
}

impl JadesSignature {
    /// Restore a flattened B-LTA signature so a later archive time-stamp can
    /// be added without changing its prior components.
    ///
    /// This checks the JWS and `etsiU` structure and preserves the original
    /// Base64url components. It does not verify the signature or validate any
    /// timestamp token; callers must do that before relying on the result.
    ///
    /// # Errors
    ///
    /// Returns an error when the serialization is malformed, the `etsiU`
    /// components are mixed or invalid, or the signature does not contain the
    /// B-T, B-LT and B-LTA structures required for renewal.
    pub fn restore_archived(serialized: &str) -> Result<Self, JadesRestoreError> {
        let flattened =
            parse_flattened_jws(serialized).ok_or(JadesRestoreError::InvalidSerialization)?;
        if !is_canonical_base64url(&flattened.protected)
            || !is_canonical_base64url(&flattened.payload)
            || flattened.signature.is_empty()
            || !is_canonical_base64url(&flattened.signature)
        {
            return Err(JadesRestoreError::InvalidSegmentEncoding);
        }

        let Some(mut header) = flattened.header else {
            return Err(JadesRestoreError::MissingEtsiU);
        };
        let Some(etsi_u) = header.remove("etsiU") else {
            return Err(JadesRestoreError::MissingEtsiU);
        };
        if !header.is_empty() {
            return Err(JadesRestoreError::UnsupportedUnprotectedParameter);
        }
        let Value::Array(serialized_components) = etsi_u else {
            return Err(JadesRestoreError::InvalidEtsiU);
        };
        if serialized_components.is_empty() {
            return Err(JadesRestoreError::InvalidEtsiU);
        }

        let mut components = Vec::with_capacity(serialized_components.len());
        let mut encoded_components = Vec::with_capacity(serialized_components.len());
        let mut encoding = None;
        for (index, serialized_component) in serialized_components.into_iter().enumerate() {
            let (component, component_encoding, encoded) = match serialized_component {
                Value::String(encoded) => {
                    let decoded = B64
                        .decode(&encoded)
                        .map_err(|_| JadesRestoreError::InvalidEtsiUEncoding { index })?;
                    if B64.encode(&decoded) != encoded {
                        return Err(JadesRestoreError::InvalidEtsiUEncoding { index });
                    }
                    let Value::Object(component) = parse_unique_json(&decoded)
                        .ok_or(JadesRestoreError::InvalidEtsiUEncoding { index })?
                    else {
                        return Err(JadesRestoreError::InvalidEtsiUComponent { index });
                    };
                    (component, EtsiUEncoding::Base64Url, Some(encoded))
                }
                Value::Object(component) => (component, EtsiUEncoding::ClearJson, None),
                _ => return Err(JadesRestoreError::InvalidEtsiUComponent { index }),
            };
            if component.len() != 1 {
                return Err(JadesRestoreError::InvalidEtsiUComponent { index });
            }
            if encoding.is_some_and(|existing| existing != component_encoding) {
                return Err(JadesRestoreError::MixedEtsiUEncoding);
            }
            encoding = Some(component_encoding);
            components.push(component);
            encoded_components.push(encoded);
        }

        let first_archive = components
            .iter()
            .position(|component| component.contains_key("arcTst"))
            .ok_or(JadesRestoreError::NotArchived)?;
        let has_signature_timestamp = components[..first_archive]
            .iter()
            .any(|component| component.contains_key("sigTst"));
        let has_long_term_evidence = components[..first_archive].iter().any(|component| {
            component.contains_key("xVals")
                || component.contains_key("rVals")
                || component.contains_key("axVals")
                || component.contains_key("arVals")
                || component.contains_key("tstVD")
                || component.contains_key("anyValData")
        });
        if !has_signature_timestamp || !has_long_term_evidence {
            return Err(JadesRestoreError::NotArchived);
        }

        let Some(encoding) = encoding else {
            return Err(JadesRestoreError::InvalidEtsiU);
        };
        let unprotected_header = JadesUnprotectedHeader::from_serialized_components(
            components,
            encoded_components,
            encoding,
        );
        Ok(Self {
            serialized: serialized.to_owned(),
            protected_b64: flattened.protected,
            payload_b64: flattened.payload,
            signature_b64: flattened.signature,
            unprotected_header: Some(unprotected_header),
            level: JadesSignatureLevel::Archived,
        })
    }

    fn from_flattened(
        protected_b64: String,
        payload_b64: String,
        signature_b64: String,
        unprotected_header: JadesUnprotectedHeader,
        level: JadesSignatureLevel,
    ) -> Result<Self, serde_json::Error> {
        let mut signature = Self {
            serialized: String::new(),
            protected_b64,
            payload_b64,
            signature_b64,
            unprotected_header: Some(unprotected_header),
            level,
        };
        signature.refresh_serialization()?;
        Ok(signature)
    }

    fn refresh_serialization(&mut self) -> Result<(), serde_json::Error> {
        let Some(unprotected_header) = &self.unprotected_header else {
            self.serialized = format!(
                "{}.{}.{}",
                self.protected_b64, self.payload_b64, self.signature_b64
            );
            return Ok(());
        };

        let mut serialization = Map::new();
        serialization.insert(
            "payload".to_owned(),
            Value::String(self.payload_b64.clone()),
        );
        serialization.insert(
            "protected".to_owned(),
            Value::String(self.protected_b64.clone()),
        );
        serialization.insert(
            "signature".to_owned(),
            Value::String(self.signature_b64.clone()),
        );
        serialization.insert("header".to_owned(), unprotected_header.to_json_value()?);
        self.serialized = serde_json::to_string(&Value::Object(serialization))?;
        Ok(())
    }

    /// Add caller-supplied validation values and move a B-T signature to the
    /// B-LT construction stage.
    ///
    /// Signature validation values are written as `xVals` and `rVals`. Values
    /// for the `sigTst` token are written as `tstVD` immediately after that
    /// component, as required by ETSI TS 119 182-1 clauses 5.3.6.1 and 6.3.
    /// The caller remains responsible for selecting complete, policy-appropriate
    /// material; this method checks only the structural representation.
    ///
    /// # Errors
    ///
    /// Returns [`JadesValidationError::RequiresSignatureTimestamp`] unless
    /// this signature was assembled with `sigTst`, or an evidence/serialization
    /// error if the supplied values cannot be represented.
    pub fn add_long_term_evidence(
        mut self,
        evidence: JadesLongTermEvidence,
    ) -> Result<Self, JadesValidationError> {
        if self.level != JadesSignatureLevel::Timestamped {
            return Err(JadesValidationError::RequiresSignatureTimestamp);
        }

        let mut unprotected_header = self
            .unprotected_header
            .take()
            .ok_or(JadesValidationError::RequiresSignatureTimestamp)?;
        if unprotected_header.count_of("sigTst") != 1 {
            return Err(JadesValidationError::RequiresSignatureTimestamp);
        }
        let sig_tst_index = unprotected_header
            .index_of("sigTst")
            .ok_or(JadesValidationError::RequiresSignatureTimestamp)?;

        let timestamp_values = evidence.signature_timestamp.validation_values()?;
        let signer_certificates = evidence.signature.certificate_values()?;
        let signer_revocation = evidence.signature.revocation_values()?;
        if timestamp_values.is_none()
            && signer_certificates.is_none()
            && signer_revocation.is_none()
        {
            return Err(JadesValidationError::EmptyEvidence);
        }

        if let Some(values) = timestamp_values {
            unprotected_header.insert(sig_tst_index + 1, "tstVD", values);
        }
        if let Some(certificates) = signer_certificates {
            unprotected_header.push("xVals", certificates);
        }
        if let Some(revocation) = signer_revocation {
            unprotected_header.push("rVals", revocation);
        }

        self.unprotected_header = Some(unprotected_header);
        self.level = JadesSignatureLevel::LongTerm;
        self.refresh_serialization()
            .map_err(JadesValidationError::Serialization)?;
        Ok(self)
    }

    /// Add the first archive time-stamp to a B-LT signature.
    ///
    /// ETSI TS 119 182-1 clause 5.3.6.2 constructs the input from the base64url
    /// payload, protected-header and signature segments, separated by periods,
    /// followed by the existing `etsiU` components without additional
    /// separators. Base64url incorporation
    /// appends their encoded strings unchanged; clear-JSON incorporation
    /// canonicalizes each component with RFC 8785 JCS. The authority must hash
    /// the supplied bytes unchanged. The archive token's `arcTst` component is
    /// appended only after the authority has received that input.
    ///
    /// # Errors
    ///
    /// Returns an error if this is not a B-LT signature, an archive time-stamp
    /// already exists, or the authority/canonicalizer/serializer fails.
    pub fn add_archive_timestamp<T: ArchiveTimestampAuthority + ?Sized>(
        self,
        authority: &T,
    ) -> Result<Self, JadesArchiveTimestampError<T::Error>> {
        self.add_archive_timestamp_with_validation(JadesValidationValues::default(), authority)
    }

    /// Add the first archive time-stamp and its optional validation values.
    ///
    /// When supplied, the archive token's validation values are appended as
    /// `tstVD` immediately after its `arcTst` component. They are not part of
    /// that token's own imprint, but are available to validate it later.
    pub fn add_archive_timestamp_with_validation<T: ArchiveTimestampAuthority + ?Sized>(
        mut self,
        archive_timestamp_validation: JadesValidationValues,
        authority: &T,
    ) -> Result<Self, JadesArchiveTimestampError<T::Error>> {
        if self.level != JadesSignatureLevel::LongTerm {
            return Err(JadesArchiveTimestampError::RequiresLongTermEvidence);
        }

        let mut unprotected_header = self
            .unprotected_header
            .take()
            .ok_or(JadesArchiveTimestampError::RequiresLongTermEvidence)?;
        if unprotected_header.count_of("arcTst") != 0 {
            return Err(JadesArchiveTimestampError::ArchiveAlreadyPresent);
        }
        let archive_timestamp_values = archive_timestamp_validation
            .validation_values()
            .map_err(JadesArchiveTimestampError::Validation)?;

        let imprint_input = archive_timestamp_input(
            &self.payload_b64,
            &self.protected_b64,
            &self.signature_b64,
            &unprotected_header,
        )
        .map_err(JadesArchiveTimestampError::Canonicalization)?;
        let token = authority
            .timestamp_archive(&imprint_input)
            .map_err(JadesArchiveTimestampError::Authority)?;
        if token.is_empty() {
            return Err(JadesArchiveTimestampError::EmptyToken);
        }

        let timestamp_value = json!({
            "tstTokens": [{
                "val": base64::engine::general_purpose::STANDARD.encode(token)
            }]
        });
        let timestamp_value = match unprotected_header.encoding() {
            EtsiUEncoding::ClearJson => {
                json!({
                    "canonAlg": RFC_8785_CANONICALIZATION_URI,
                    "tstTokens": timestamp_value["tstTokens"].clone(),
                })
            }
            EtsiUEncoding::Base64Url => timestamp_value,
        };
        unprotected_header.push("arcTst", timestamp_value);
        if let Some(values) = archive_timestamp_values {
            unprotected_header.push("tstVD", values);
        }
        self.unprotected_header = Some(unprotected_header);
        self.level = JadesSignatureLevel::Archived;
        self.refresh_serialization()
            .map_err(JadesArchiveTimestampError::Serialization)?;
        Ok(self)
    }

    /// Renew the archive time-stamp while preserving all previously covered
    /// components.
    ///
    /// Any newly required validation data is appended as `anyValData` after the
    /// prior archive time-stamp and is therefore covered by the new archive
    /// token without changing the earlier archive imprint. If no new values are
    /// needed, an empty set is accepted and no `anyValData` component is added.
    /// The caller determines what is needed to validate earlier time-stamps and
    /// other signed objects.
    ///
    /// # Errors
    ///
    /// Returns an error unless this signature already has an archive
    /// time-stamp, or if validation values, the authority, canonicalizer, or
    /// serializer fails.
    pub fn renew_archive_timestamp<T: ArchiveTimestampAuthority + ?Sized>(
        self,
        renewal_evidence: JadesValidationValues,
        authority: &T,
    ) -> Result<Self, JadesArchiveTimestampError<T::Error>> {
        self.renew_archive_timestamp_with_validation(
            renewal_evidence,
            JadesValidationValues::default(),
            authority,
        )
    }

    /// Renew an archive time-stamp and include validation values for the new
    /// archive token after its `arcTst` component.
    pub fn renew_archive_timestamp_with_validation<T: ArchiveTimestampAuthority + ?Sized>(
        mut self,
        renewal_evidence: JadesValidationValues,
        archive_timestamp_validation: JadesValidationValues,
        authority: &T,
    ) -> Result<Self, JadesArchiveTimestampError<T::Error>> {
        if self.level != JadesSignatureLevel::Archived {
            return Err(JadesArchiveTimestampError::RequiresArchiveTimestamp);
        }

        let mut unprotected_header = self
            .unprotected_header
            .take()
            .ok_or(JadesArchiveTimestampError::RequiresArchiveTimestamp)?;
        if let Some(values) = renewal_evidence
            .validation_values()
            .map_err(JadesArchiveTimestampError::Validation)?
        {
            unprotected_header.push("anyValData", values);
        }
        let archive_timestamp_values = archive_timestamp_validation
            .validation_values()
            .map_err(JadesArchiveTimestampError::Validation)?;

        let imprint_input = archive_timestamp_input(
            &self.payload_b64,
            &self.protected_b64,
            &self.signature_b64,
            &unprotected_header,
        )
        .map_err(JadesArchiveTimestampError::Canonicalization)?;
        let token = authority
            .timestamp_archive(&imprint_input)
            .map_err(JadesArchiveTimestampError::Authority)?;
        if token.is_empty() {
            return Err(JadesArchiveTimestampError::EmptyToken);
        }

        let timestamp_value = json!({
            "tstTokens": [{
                "val": base64::engine::general_purpose::STANDARD.encode(token)
            }]
        });
        let timestamp_value = match unprotected_header.encoding() {
            EtsiUEncoding::ClearJson => {
                json!({
                    "canonAlg": RFC_8785_CANONICALIZATION_URI,
                    "tstTokens": timestamp_value["tstTokens"].clone(),
                })
            }
            EtsiUEncoding::Base64Url => timestamp_value,
        };
        unprotected_header.push("arcTst", timestamp_value);
        if let Some(values) = archive_timestamp_values {
            unprotected_header.push("tstVD", values);
        }
        self.unprotected_header = Some(unprotected_header);
        self.refresh_serialization()
            .map_err(JadesArchiveTimestampError::Serialization)?;
        Ok(self)
    }

    /// The serialized JWS value.
    ///
    /// This is compact serialization for B-B and flattened JSON serialization
    /// when unprotected JAdES components are present.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.serialized
    }

    /// Consume into the serialized JWS string.
    #[must_use]
    pub fn into_string(self) -> String {
        self.serialized
    }
}

impl std::fmt::Display for JadesSignature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.serialized)
    }
}

fn archive_timestamp_input(
    payload_b64: &str,
    protected_b64: &str,
    signature_b64: &str,
    unprotected_header: &JadesUnprotectedHeader,
) -> anyhow::Result<Vec<u8>> {
    let mut input = Vec::new();
    input.extend_from_slice(payload_b64.as_bytes());
    input.push(b'.');
    input.extend_from_slice(protected_b64.as_bytes());
    input.push(b'.');
    input.extend_from_slice(signature_b64.as_bytes());
    input.push(b'.');

    for (component, encoded_component) in unprotected_header
        .components()
        .iter()
        .zip(unprotected_header.encoded_components())
    {
        let component = Value::Object(component.clone());
        match unprotected_header.encoding() {
            EtsiUEncoding::ClearJson => {
                let canonical = crate::jws::canonical::canonicalize(&component)?;
                input.extend_from_slice(&canonical);
            }
            EtsiUEncoding::Base64Url => match encoded_component {
                Some(encoded) => input.extend_from_slice(encoded.as_bytes()),
                None => {
                    input.extend_from_slice(B64.encode(serde_json::to_vec(&component)?).as_bytes())
                }
            },
        }
    }

    Ok(input)
}

fn is_canonical_base64url(value: &str) -> bool {
    B64.decode(value)
        .is_ok_and(|decoded| B64.encode(decoded) == value)
}

/// Prepare a JAdES-B-B signature over `payload` with an attached payload.
///
/// The payload is carried inside the signature, so no `sigD` is emitted and
/// therefore no `crit` — see [`JadesHeader`] for why the standard now
/// deliberately permits that.
///
/// # Errors
///
/// Propagates header construction failure — principally a missing or empty
/// signing-certificate reference, which TS 119 182-1 clause 5.1.7 makes
/// mandatory.
pub fn prepare(header: &JadesHeader, payload: &[u8]) -> Result<PreparedJades, JadesError> {
    let header_b64 = B64.encode(header.to_json_bytes()?);
    let payload_b64 = B64.encode(payload);
    let signing_input = format!("{header_b64}.{payload_b64}").into_bytes();
    Ok(PreparedJades {
        header_b64,
        payload_b64,
        signing_input,
    })
}
