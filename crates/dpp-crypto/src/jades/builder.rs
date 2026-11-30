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
//!
//! # Nothing that can fail is consumed
//!
//! Every step that reaches a time-stamping authority borrows its inputs. A
//! signature value bought from a remote seal service, or a signature that has taken
//! days to bring to B-LT, must not be lost because a time-stamping service timed out:
//! the caller keeps what it passed in and tries again.

use base64::Engine;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::error::JadesRestoreError;
use super::header::{EtsiUEncoding, JadesError, JadesHeader, JadesUnprotectedHeader};
use super::timestamp::{
    ArchiveTimestampAuthority, JadesArchiveTimestampError, JadesTimestampError, TimestampAuthority,
    is_time_stamp_token,
};
use super::validation::{JadesLongTermEvidence, JadesValidationError, JadesValidationValues};
use crate::jws::verifier::{parse_flattened_jws, parse_unique_json};

const B64: base64::engine::general_purpose::GeneralPurpose =
    base64::engine::general_purpose::URL_SAFE_NO_PAD;
/// ETSI's `pkiOb.val` and `tstToken.val` are base64 (RFC 4648 clause 4), not base64url.
const B64_STANDARD: base64::engine::general_purpose::GeneralPurpose =
    base64::engine::general_purpose::STANDARD;
const RFC_8785_CANONICALIZATION_URI: &str = "https://www.rfc-editor.org/rfc/rfc8785";

/// Components ETSI TS 119 182-1 Table 1 forbids at B-LT and B-LTA, and discourages at B-T
/// because a signature carrying them cannot reach a higher level without losing them.
/// They hold references to validation material, where B-LT holds the material.
const REFERENCE_COMPONENTS: [&str; 6] = ["xRefs", "axRefs", "rRefs", "arRefs", "sigRTst", "rfsTst"];

/// Components Table 1 gives cardinality "0 or 1" at B-LT and B-LTA.
const AT_MOST_ONCE_COMPONENTS: [&str; 4] = ["xVals", "rVals", "axVals", "arVals"];

/// Components that carry validation material for the signature or its time-stamps.
const EVIDENCE_COMPONENTS: [&str; 6] =
    ["xVals", "rVals", "axVals", "arVals", "anyValData", "tstVD"];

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
    /// to the B-T signature time-stamp. The result is not at a stage this crate
    /// can augment: [`JadesSignature::restore`] reads a serialization back into one
    /// that is, once its components pass the checks that restoration applies.
    ///
    /// # Errors
    ///
    /// Returns the JSON serialization error if the flattened JWS could not be
    /// serialized.
    pub fn assemble_with_unprotected_header(
        &self,
        signature: &[u8],
        unprotected_header: JadesUnprotectedHeader,
    ) -> Result<JadesSignature, serde_json::Error> {
        JadesSignature::from_flattened(
            self.header_b64.clone(),
            self.payload_b64.clone(),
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
    /// whose message imprint matches the supplied value. What this method does
    /// check is the token's outer shape, so that the whole `TimeStampResp`, base64
    /// text or a truncated buffer is refused here rather than written into a
    /// signature that fails only when someone validates it.
    ///
    /// Nothing is consumed: when the port fails, `self` and `signature` are as
    /// they were, and the call can be repeated without signing again.
    ///
    /// # Errors
    ///
    /// Returns [`JadesTimestampError::EmptySignature`] for an empty signature,
    /// [`JadesTimestampError::Authority`] if the port fails,
    /// [`JadesTimestampError::EmptyToken`] if it returns no token,
    /// [`JadesTimestampError::NotATimeStampToken`] if the bytes are not an RFC 3161
    /// `TimeStampToken`, or [`JadesTimestampError::Serialization`] if the flattened
    /// JWS cannot be serialized.
    pub fn assemble_with_timestamp<T: TimestampAuthority + ?Sized>(
        &self,
        signature: &[u8],
        authority: &T,
    ) -> Result<JadesSignature, JadesTimestampError<T::Error>> {
        self.assemble_with_timestamp_with_encoding(signature, authority, EtsiUEncoding::Base64Url)
    }

    /// Obtain an RFC 3161 time-stamp token and encode the `etsiU` component
    /// using the selected ETSI representation.
    ///
    /// Base64url incorporation is broadly interoperable and is what an independent validator
    /// (DSS) is checked against. Clear-JSON
    /// incorporation is available when the relying parties support the
    /// canonicalization algorithm identified in `arcTst.canonAlg`.
    ///
    /// # Errors
    ///
    /// As [`Self::assemble_with_timestamp`].
    pub fn assemble_with_timestamp_with_encoding<T: TimestampAuthority + ?Sized>(
        &self,
        signature: &[u8],
        authority: &T,
        encoding: EtsiUEncoding,
    ) -> Result<JadesSignature, JadesTimestampError<T::Error>> {
        if signature.is_empty() {
            return Err(JadesTimestampError::EmptySignature);
        }
        let signature_value = B64.encode(signature);
        let token = authority
            .timestamp(signature_value.as_bytes())
            .map_err(JadesTimestampError::Authority)?;
        if token.is_empty() {
            return Err(JadesTimestampError::EmptyToken);
        }
        if !is_time_stamp_token(&token) {
            return Err(JadesTimestampError::NotATimeStampToken);
        }

        let unprotected_header = JadesUnprotectedHeader::new_with_encoding(
            "sigTst",
            json!({
                "tstTokens": [{
                    "val": B64_STANDARD.encode(token)
                }]
            }),
            encoding,
        );
        JadesSignature::from_flattened(
            self.header_b64.clone(),
            self.payload_b64.clone(),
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

/// How far a signature has been taken, which decides the next step it accepts. Private
/// because the stage is a fact about the components, and [`JadesSignature::restore`]
/// reads it off them rather than trusting a caller's say-so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JadesSignatureLevel {
    Basic,
    Timestamped,
    LongTerm,
    ArchiveTimestamped,
    Custom,
}

impl JadesSignature {
    /// Restore a flattened B-LTA signature so a later archive time-stamp can
    /// be added without changing its prior components.
    ///
    /// [`Self::restore`], and in addition the signature must already carry an archive
    /// time-stamp.
    ///
    /// # Errors
    ///
    /// Everything [`Self::restore`] returns, and [`JadesRestoreError::NotArchived`]
    /// for a signature that has no `arcTst`.
    pub fn restore_archived(serialized: &str) -> Result<Self, JadesRestoreError> {
        let restored = Self::restore(serialized)?;
        if restored.level != JadesSignatureLevel::ArchiveTimestamped {
            return Err(JadesRestoreError::NotArchived);
        }
        Ok(restored)
    }

    /// Restore a serialized B-T, B-LT or B-LTA signature, so that the next stage
    /// can be added after the process that built it has gone.
    ///
    /// A signature is usually taken to B-LT and B-LTA long after it was signed, when
    /// revocation data exists and an archive time-stamp is due. The stage a signature has
    /// reached lives only in memory, so without this a restart ends its lifecycle.
    /// The stage is read from the components: a `sigTst` and nothing else is B-T; validation
    /// material (`xVals`, `rVals`, `axVals`, `arVals`, `anyValData` or `tstVD`) ahead of any
    /// `arcTst` is B-LT; an `arcTst` after both is B-LTA. Components are preserved as they were
    /// serialized, byte for byte under Base64url incorporation, because an archive
    /// time-stamp covers them as written.
    ///
    /// **This checks structure, and only structure.** It does not verify the signature, the
    /// time-stamp tokens, their message imprints, the certificates or the revocation data;
    /// callers must do that before relying on the result. What it refuses is what the next
    /// stage cannot be built on:
    ///
    /// - a protected header with `sigD`, `crit`, or `b64` other than `true`, which change
    ///   the input of an archive time-stamp (clause 5.3.6.2.3, steps 1 and 2) in ways this
    ///   crate does not build;
    /// - references where Table 1 wants validation material (`xRefs`, `axRefs`, `rRefs`,
    ///   `arRefs`, `sigRTst`, `rfsTst`), and a second `xVals`, `rVals`, `axVals` or
    ///   `arVals`;
    /// - a `sigTst` or `arcTst` that is not a well-formed RFC 3161 container, a `sigTst`
    ///   holding more than one token, or a `canonAlg` that contradicts how the `etsiU`
    ///   array is incorporated;
    /// - an `etsiU` array that mixes clear JSON and Base64url, or a segment that is not
    ///   canonical base64url.
    ///
    /// # Errors
    ///
    /// A [`JadesRestoreError`] naming the first thing that failed.
    pub fn restore(serialized: &str) -> Result<Self, JadesRestoreError> {
        let flattened =
            parse_flattened_jws(serialized).ok_or(JadesRestoreError::InvalidSerialization)?;
        if !is_canonical_base64url(&flattened.protected)
            || !is_canonical_base64url(&flattened.payload)
            || flattened.signature.is_empty()
            || !is_canonical_base64url(&flattened.signature)
        {
            return Err(JadesRestoreError::InvalidSegmentEncoding);
        }
        reject_unsupported_protected_parameters(&flattened.protected)?;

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
        let Some(encoding) = encoding else {
            return Err(JadesRestoreError::InvalidEtsiU);
        };

        validate_components(&components, encoding)?;
        let level = restored_level(&components)?;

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
            level,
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
    /// Returns a new signature; `self` is untouched.
    ///
    /// # Errors
    ///
    /// Returns [`JadesValidationError::RequiresSignatureTimestamp`] unless
    /// this signature is at B-T, whether assembled with `sigTst` or restored;
    /// [`JadesValidationError::MultipleSignatureTimestamps`] when it carries
    /// several; or an evidence/serialization error if the supplied values cannot be
    /// represented.
    pub fn add_long_term_evidence(
        &self,
        evidence: JadesLongTermEvidence,
    ) -> Result<Self, JadesValidationError> {
        if self.level != JadesSignatureLevel::Timestamped {
            return Err(JadesValidationError::RequiresSignatureTimestamp);
        }

        let mut unprotected_header = self
            .unprotected_header
            .clone()
            .ok_or(JadesValidationError::RequiresSignatureTimestamp)?;
        match unprotected_header.count_of("sigTst") {
            1 => {}
            0 => return Err(JadesValidationError::RequiresSignatureTimestamp),
            _ => return Err(JadesValidationError::MultipleSignatureTimestamps),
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

        let mut long_term = self.clone();
        long_term.unprotected_header = Some(unprotected_header);
        long_term.level = JadesSignatureLevel::LongTerm;
        long_term
            .refresh_serialization()
            .map_err(JadesValidationError::Serialization)?;
        Ok(long_term)
    }

    /// Add the first archive time-stamp to a B-LT signature.
    ///
    /// ETSI TS 119 182-1 clause 5.3.6.2.3 builds the input from the base64url
    /// payload, protected-header and signature segments, each followed by a period,
    /// and then the `etsiU` components that precede the new `arcTst`, in order and
    /// with no separator between them: `payload '.' protected '.' signature '.'
    /// component*`. Under Base64url incorporation each component is its encoded
    /// string, appended unchanged; under clear-JSON incorporation (clause 5.3.6.2.4)
    /// each is canonicalized on its own with RFC 8785 JCS. Neither is a canonicalization
    /// of the whole input, and the authority must hash the supplied bytes unchanged.
    /// The archive token's `arcTst` component is appended only after the authority has
    /// received that input.
    ///
    /// Returns a new signature; `self` is untouched, so a failed authority costs nothing.
    ///
    /// # Errors
    ///
    /// Returns an error if this is not a B-LT signature, an archive time-stamp
    /// already exists, or the authority/canonicalizer/serializer fails.
    pub fn add_archive_timestamp<T: ArchiveTimestampAuthority + ?Sized>(
        &self,
        authority: &T,
    ) -> Result<Self, JadesArchiveTimestampError<T::Error>> {
        self.add_archive_timestamp_with_validation(JadesValidationValues::default(), authority)
    }

    /// Add the first archive time-stamp and its optional validation values.
    ///
    /// When supplied, the archive token's validation values are appended as
    /// `tstVD` immediately after its `arcTst` component. They are not part of
    /// that token's own imprint, but are available to validate it later.
    ///
    /// # Errors
    ///
    /// As [`Self::add_archive_timestamp`].
    pub fn add_archive_timestamp_with_validation<T: ArchiveTimestampAuthority + ?Sized>(
        &self,
        archive_timestamp_validation: JadesValidationValues,
        authority: &T,
    ) -> Result<Self, JadesArchiveTimestampError<T::Error>> {
        match self.level {
            JadesSignatureLevel::LongTerm => {}
            // Said apart from the other refusals because it has a different remedy.
            JadesSignatureLevel::ArchiveTimestamped => {
                return Err(JadesArchiveTimestampError::ArchiveAlreadyPresent);
            }
            _ => return Err(JadesArchiveTimestampError::RequiresLongTermEvidence),
        }

        let unprotected_header = self
            .unprotected_header
            .clone()
            .ok_or(JadesArchiveTimestampError::RequiresLongTermEvidence)?;
        self.with_archive_timestamp(unprotected_header, &archive_timestamp_validation, authority)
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
    /// Returns a new signature; `self` is untouched.
    ///
    /// # Errors
    ///
    /// Returns an error unless this signature already has an archive
    /// time-stamp, or if validation values, the authority, canonicalizer, or
    /// serializer fails.
    pub fn renew_archive_timestamp<T: ArchiveTimestampAuthority + ?Sized>(
        &self,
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
    ///
    /// # Errors
    ///
    /// As [`Self::renew_archive_timestamp`].
    pub fn renew_archive_timestamp_with_validation<T: ArchiveTimestampAuthority + ?Sized>(
        &self,
        renewal_evidence: JadesValidationValues,
        archive_timestamp_validation: JadesValidationValues,
        authority: &T,
    ) -> Result<Self, JadesArchiveTimestampError<T::Error>> {
        if self.level != JadesSignatureLevel::ArchiveTimestamped {
            return Err(JadesArchiveTimestampError::RequiresArchiveTimestamp);
        }

        let mut unprotected_header = self
            .unprotected_header
            .clone()
            .ok_or(JadesArchiveTimestampError::RequiresArchiveTimestamp)?;
        if let Some(values) = renewal_evidence
            .validation_values()
            .map_err(JadesArchiveTimestampError::Validation)?
        {
            unprotected_header.push("anyValData", values);
        }
        self.with_archive_timestamp(unprotected_header, &archive_timestamp_validation, authority)
    }

    /// Time-stamp `unprotected_header` as it stands and append the `arcTst`, and its
    /// `tstVD`, to it. Shared by creation and renewal, which differ only in what they
    /// put in front of it.
    fn with_archive_timestamp<T: ArchiveTimestampAuthority + ?Sized>(
        &self,
        mut unprotected_header: JadesUnprotectedHeader,
        archive_timestamp_validation: &JadesValidationValues,
        authority: &T,
    ) -> Result<Self, JadesArchiveTimestampError<T::Error>> {
        // Everything that can be refused locally is refused before the authority is asked.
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
        if !is_time_stamp_token(&token) {
            return Err(JadesArchiveTimestampError::NotATimeStampToken);
        }

        let mut container = json!({
            "tstTokens": [{
                "val": B64_STANDARD.encode(token)
            }]
        });
        if unprotected_header.encoding() == EtsiUEncoding::ClearJson {
            container["canonAlg"] = Value::String(RFC_8785_CANONICALIZATION_URI.to_owned());
        }
        unprotected_header.push("arcTst", container);
        if let Some(values) = archive_timestamp_values {
            unprotected_header.push("tstVD", values);
        }

        let mut archived = self.clone();
        archived.unprotected_header = Some(unprotected_header);
        archived.level = JadesSignatureLevel::ArchiveTimestamped;
        archived
            .refresh_serialization()
            .map_err(JadesArchiveTimestampError::Serialization)?;
        Ok(archived)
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

/// The input of an archive time-stamp, ETSI TS 119 182-1 clause 5.3.6.2.3 steps 1 to 7
/// for an attached, base64url-encoded payload: `payload '.' protected '.' signature '.'`
/// and then the `etsiU` components in array order.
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

    for (index, component) in unprotected_header.components().iter().enumerate() {
        match unprotected_header.encoding() {
            EtsiUEncoding::ClearJson => {
                let canonical =
                    crate::jws::canonical::canonicalize(&Value::Object(component.clone()))?;
                input.extend_from_slice(&canonical);
            }
            // The same function writes the component into the serialization, so what is
            // hashed is what is carried.
            EtsiUEncoding::Base64Url => {
                input.extend_from_slice(unprotected_header.base64url_component(index)?.as_bytes());
            }
        }
    }

    Ok(input)
}

fn is_canonical_base64url(value: &str) -> bool {
    B64.decode(value)
        .is_ok_and(|decoded| B64.encode(decoded) == value)
}

/// Refuse a protected header whose parameters change what an archive time-stamp covers.
///
/// Clause 5.3.6.2.3 starts the input with the payload, and says which payload: the
/// base64url-encoded one, unless `b64` is `false` (the raw payload) or `sigD` is present
/// (the bytes the `sigD` parameters select). `crit` is what `sigD` and `b64: false` require
/// alongside them. This crate builds the first form only, and a signature in either of the
/// others would be renewed over bytes no validator reconstructs.
fn reject_unsupported_protected_parameters(protected_b64: &str) -> Result<(), JadesRestoreError> {
    let header = B64
        .decode(protected_b64)
        .ok()
        .and_then(|bytes| parse_unique_json(&bytes))
        .and_then(|value| match value {
            Value::Object(header) => Some(header),
            _ => None,
        })
        .ok_or(JadesRestoreError::InvalidSerialization)?;
    for name in ["sigD", "crit"] {
        if header.contains_key(name) {
            return Err(JadesRestoreError::UnsupportedProtectedParameter {
                name: name.to_owned(),
            });
        }
    }
    if header
        .get("b64")
        .is_some_and(|value| value != &Value::Bool(true))
    {
        return Err(JadesRestoreError::UnsupportedProtectedParameter {
            name: "b64".to_owned(),
        });
    }
    Ok(())
}

/// The structural rules of ETSI TS 119 182-1 Table 1 that a later stage is built on.
fn validate_components(
    components: &[Map<String, Value>],
    encoding: EtsiUEncoding,
) -> Result<(), JadesRestoreError> {
    for (index, component) in components.iter().enumerate() {
        let Some((name, value)) = component.iter().next() else {
            return Err(JadesRestoreError::InvalidEtsiUComponent { index });
        };
        if let Some(name) = REFERENCE_COMPONENTS
            .iter()
            .copied()
            .find(|forbidden| *forbidden == name.as_str())
        {
            return Err(JadesRestoreError::ForbiddenComponent { index, name });
        }
        match name.as_str() {
            "sigTst" => validate_timestamp_container(index, "sigTst", value, encoding)?,
            "arcTst" => validate_timestamp_container(index, "arcTst", value, encoding)?,
            _ => {}
        }
    }
    for name in AT_MOST_ONCE_COMPONENTS {
        if components
            .iter()
            .filter(|component| component.contains_key(name))
            .count()
            > 1
        {
            return Err(JadesRestoreError::DuplicateComponent { name });
        }
    }
    Ok(())
}

/// A `sigTst` or `arcTst`: a `tstContainer` of RFC 3161 tokens, clause 5.4.3.3.
fn validate_timestamp_container(
    index: usize,
    name: &'static str,
    value: &Value,
    encoding: EtsiUEncoding,
) -> Result<(), JadesRestoreError> {
    let invalid = JadesRestoreError::InvalidTimestampContainer { index, name };
    let inconsistent = JadesRestoreError::InconsistentCanonicalization { index, name };

    let Some(container) = value.as_object() else {
        return Err(invalid);
    };
    if container
        .keys()
        .any(|member| member != "canonAlg" && member != "tstTokens")
    {
        return Err(invalid);
    }
    let Some(tokens) = container
        .get("tstTokens")
        .and_then(Value::as_array)
        .filter(|tokens| !tokens.is_empty())
    else {
        return Err(invalid);
    };
    if name == "sigTst" && tokens.len() != 1 {
        return Err(invalid);
    }
    for token in tokens {
        // For an RFC 3161 token `type`, `encoding` and `specRef` shall not be present, and
        // baseline signatures carry nothing else (clauses 5.4.3.3 and 6.3).
        let Some(token) = token.as_object().filter(|token| token.len() == 1) else {
            return Err(invalid);
        };
        let is_token = token
            .get("val")
            .and_then(Value::as_str)
            .and_then(|val| B64_STANDARD.decode(val).ok())
            .is_some_and(|der| is_time_stamp_token(&der));
        if !is_token {
            return Err(invalid);
        }
    }

    match (container.get("canonAlg"), name, encoding) {
        (None, "arcTst", EtsiUEncoding::ClearJson) => Err(inconsistent),
        (Some(_), "sigTst", _) | (Some(_), _, EtsiUEncoding::Base64Url) => Err(inconsistent),
        (Some(algorithm), _, EtsiUEncoding::ClearJson) if !algorithm.is_string() => Err(invalid),
        _ => Ok(()),
    }
}

/// Which stage the components say the signature has reached.
fn restored_level(
    components: &[Map<String, Value>],
) -> Result<JadesSignatureLevel, JadesRestoreError> {
    let first_archive = components
        .iter()
        .position(|component| component.contains_key("arcTst"));
    let before_archive = &components[..first_archive.unwrap_or(components.len())];

    if !before_archive
        .iter()
        .any(|component| component.contains_key("sigTst"))
    {
        return Err(JadesRestoreError::MissingSignatureTimestamp);
    }
    let has_long_term_evidence = before_archive.iter().any(|component| {
        EVIDENCE_COMPONENTS
            .iter()
            .any(|name| component.contains_key(*name))
    });
    match (first_archive, has_long_term_evidence) {
        (Some(_), true) => Ok(JadesSignatureLevel::ArchiveTimestamped),
        // An archive time-stamp over a signature with no evidence is not B-LTA: Table 1
        // asks for the material before the time-stamp that preserves it.
        (Some(_), false) => Err(JadesRestoreError::NotArchived),
        (None, true) => Ok(JadesSignatureLevel::LongTerm),
        (None, false) => Ok(JadesSignatureLevel::Timestamped),
    }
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
