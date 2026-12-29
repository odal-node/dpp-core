//! The JAdES protected header — and which parameters ETSI TS 119 182-1
//! actually requires at the B-B level.
//!
//! Every rule below is transcribed from V1.2.1 (2024-07), not recalled. The
//! clause numbers are here so a reader can check rather than trust.

use base64::Engine;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

/// Why a header could not be built.
///
/// A header parameter that is present and empty is not a present parameter.
/// *Omitting* the signing-certificate reference entirely is unrepresentable —
/// [`JadesHeader`] takes a [`CertificateRef`] rather than an
/// `Option<CertificateRef>` — but the variants' fields are public, so invalid
/// encodings still need to be checked when serialising.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum JadesError {
    /// `alg` is empty or contains only whitespace.
    #[error("alg is empty or contains only whitespace")]
    EmptyAlgorithm,
    /// `alg` is not a registered JOSE digital signature algorithm.
    ///
    /// A JAdES signature is a digital signature that a signing certificate backs
    /// (clauses 5.1.2 and 5.1.7): `none` is an unsecured JWS and carries no signature at
    /// all, `HS256`, `HS384` and `HS512` are message authentication codes, which a relying
    /// party holding only the certificate cannot check, and the key-management and
    /// content-encryption algorithms (`RSA-OAEP`, `A128KW`, `ECDH-ES` and the rest) name no
    /// signature at all.
    #[error(
        "alg {alg:?} is not a digital signature algorithm, so it cannot make a JAdES \
         signature (TS 119 182-1 clause 5.1.2)"
    )]
    NotADigitalSignatureAlgorithm {
        /// The refused `alg` value.
        alg: String,
    },
    /// `cty` was supplied without a content type value.
    #[error("cty is empty or contains only whitespace")]
    EmptyContentType,
    /// `x5c` was supplied with no certificates in it.
    ///
    /// A chain is the certificate reference, so an empty one leaves the
    /// signature with none — the case clause 5.1.7 forbids, reached through the
    /// one door the type cannot close.
    #[error(
        "x5c was supplied with no certificates, leaving the signature without \
         the certificate reference TS 119 182-1 clause 5.1.7 requires"
    )]
    EmptyCertificateChain,
    /// `x5t#S256` was supplied as an empty string.
    ///
    /// Table 1 gives the digest reference cardinality 1, and a parameter
    /// serialised as `""` references no certificate — so the signature would
    /// carry the header without carrying the reference.
    #[error(
        "x5t#S256 was supplied as an empty string, so the signature carries \
         the parameter without the signing-certificate reference TS 119 182-1 \
         Table 1 gives cardinality 1"
    )]
    EmptyThumbprint,
    /// An `x5c` chain entry is invalid or decodes to an empty value.
    #[error("x5c certificate at index {index} is not valid non-empty standard base64")]
    InvalidCertificateEncoding {
        /// Zero-based index of the invalid certificate in `x5c`.
        index: usize,
    },
    /// `x5t#S256` is not base64url encoding of exactly 32 bytes.
    #[error("x5t#S256 is not base64url encoding of exactly 32 bytes")]
    InvalidThumbprintEncoding,
    /// `x5t#S256` is not the SHA-256 digest of the first `x5c` certificate.
    ///
    /// The two halves of [`CertificateRef::ChainWithThumbprint`] must name the
    /// same signing certificate. Otherwise the header would reference one
    /// certificate and carry another.
    #[error(
        "x5t#S256 is not the SHA-256 digest of the first x5c certificate, so the \
         signature would reference one certificate and carry another"
    )]
    ThumbprintMismatch,
    /// The protected-header JSON could not be serialized.
    #[error("JAdES protected-header JSON serialization failed")]
    Serialization,
}

/// The JOSE `alg` values that name a digital signature, from the IANA registry of JSON Web
/// Signature and Encryption Algorithms: RFC 7518 clause 3 (`RS*`, `PS*`, `ES*`), RFC 8037
/// (`EdDSA`) and RFC 9864 (`Ed25519`, `Ed448`). The MACs (`HS*`), `none` and every
/// key-management or content-encryption identifier are not here. Which of these a signer
/// offers is its own business; a signature algorithm this list lacks is added to it.
const SIGNATURE_ALGORITHMS: [&str; 12] = [
    "RS256", "RS384", "RS512", "PS256", "PS384", "PS512", "ES256", "ES384", "ES512", "EdDSA",
    "Ed25519", "Ed448",
];

/// Whether a JOSE `alg` names a digital signature, as opposed to `none`, a MAC or an
/// encryption algorithm.
pub(crate) fn is_digital_signature_algorithm(alg: &str) -> bool {
    SIGNATURE_ALGORITHMS.contains(&alg)
}

/// How the signing certificate is identified inside the signed header.
///
/// Clause 5.1.7: *"A JAdES signature shall have at least one of the following
/// header parameters in its JWS Protected Header: `x5t#S256`, `x5c`, `sigX5ts`,
/// or `x5t#o`."* Requiring this type rather than an `Option` of it is how that
/// "at least one" is enforced — the two forms modelled here are the two in
/// common use.
///
/// Both are signed, so both bind the signature to a certificate. They differ in
/// what a verifier has to already possess.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CertificateRef {
    /// `x5t#S256` — the base64url-encoded SHA-256 digest of the DER-encoded
    /// signing certificate (RFC 7515 clause 4.1.8).
    ///
    /// Compact, and it commits to exactly one certificate — but a verifier that
    /// does not already hold that certificate cannot obtain it from the
    /// signature.
    ///
    /// # 🚨 Conformant to the standard, and outside the EU profile
    ///
    /// This satisfies TS 119 182-1 clause 5.1.7 and Table 1, so it is a valid
    /// JAdES baseline signature. It is **not** in the Annex I format Member
    /// State public sector bodies must recognise from 23 February 2027.
    ///
    /// Commission Implementing Regulation (EU) 2026/248 (OJ L, 2026/248 of
    /// 3.2.2026), which repealed Commission Implementing Decision (EU) 2015/1506
    /// and lays down the formats of advanced electronic signatures and seals
    /// those bodies must recognise, lists JAdES in its **Annex I** with one
    /// adaptation: it replaces clause 5.1.8 so that the `x5c` header parameter
    /// **shall be present** in the JAdES signature, as a signed or unsigned
    /// header parameter. Annex I's recognition requirements apply from
    /// 23 February 2027 under Article 6. Plain TS 119 182-1 leaves `x5c` optional
    /// — clause 5.1.7 asks for *at least one* of `x5t#S256`, `x5c`, `sigX5ts` or
    /// `x5t#o`. The EU adaptation adds `x5c` on top of that.
    ///
    /// So this variant carries no `x5c` and falls outside Annex I, while
    /// [`Chain`](Self::Chain) has `x5c` and fails Table 1, and
    /// [`ChainWithThumbprint`](Self::ChainWithThumbprint) satisfies both. Ask
    /// [`is_eu_recognised_profile`](Self::is_eu_recognised_profile) rather than
    /// matching on the variant.
    ///
    /// It is kept because it is a legitimate JAdES signature and this crate is
    /// not EU-only.
    Thumbprint(String),
    /// `x5c` — the certificate chain, each entry a **base64** (not base64url,
    /// and not padded differently) DER certificate, signing certificate first
    /// (RFC 7515 clause 4.1.6).
    ///
    /// Larger, and self-contained: a verifier gets the certificate with the
    /// signature. For a passport that has to stay verifiable for years, this is
    /// usually the one worth the bytes — the alternative assumes a certificate
    /// is still retrievable from somewhere when it matters.
    ///
    /// **On its own this is not enough for a baseline signature.** See
    /// [`Self::ChainWithThumbprint`].
    Chain(Vec<String>),
    /// `x5c` **and** `x5t#S256` together — the chain, plus a digest reference
    /// to the signing certificate. **The form to use.**
    ///
    /// # Why both, when clause 5.1.7 says one is enough
    ///
    /// Because 5.1.7 and Table 1 are answering different questions, and only
    /// reading both makes the difference visible.
    ///
    /// Clause 5.1.7 states the minimum for *a JAdES signature*: at least one of
    /// `x5t#S256`, `x5c`, `sigX5ts` or `x5t#o`. Table 1 states what a *baseline*
    /// signature requires, and there the service "signing a reference of the
    /// signing certificate" has cardinality **1** with only the three digest
    /// forms as its options — `x5c` is a separate row entirely.
    ///
    /// So a signature carrying `x5c` alone satisfies 5.1.7 and is still not
    /// B-B. The European Commission's DSS says so directly: it reported such a
    /// signature as form JAdES at level **`JSON-NOT-ETSI`**, warning that *"the
    /// signed attribute: 'signing-certificate' is absent"*.
    ///
    /// That was found by an outside implementation, not by reading — which is
    /// what an oracle is for. Clause 5.1.7 NOTE 1 explicitly contemplates the
    /// simultaneous presence of these parameters, so carrying both is
    /// conformant and gets the self-containment of the chain as well.
    ChainWithThumbprint {
        /// Base64 DER certificates, signing certificate first (RFC 7515 4.1.6).
        chain: Vec<String>,
        /// Base64url SHA-256 of the signing certificate's DER (RFC 7515 4.1.8).
        thumbprint: String,
    },
}

impl CertificateRef {
    /// Whether a signature carrying this reference has the certificate-reference
    /// shape in the Annex I JAdES format Member State public sector bodies must
    /// recognise from 23 February 2027.
    ///
    /// The property that actually matters, named so a caller does not have to
    /// know which JOSE header parameters mean what — the same shape as
    /// `SealConformanceLevel::survives_certificate_expiry` in `dpp-domain`.
    ///
    /// `true` requires **both** legs, and they come from different documents:
    ///
    /// - **`x5c` present** — Commission Implementing Regulation (EU) 2026/248,
    ///   Annex I, which replaces TS 119 182-1 clause 5.1.8 with a text reading
    ///   that the `x5c` header parameter *"shall be present in the JAdES
    ///   signature, either as a signed or unsigned header parameter"*. The
    ///   unadapted standard leaves it optional.
    /// - **a digest reference present** — TS 119 182-1 Table 1, where the
    ///   baseline service "signing a reference of the signing certificate" has
    ///   cardinality 1 and offers only the three digest forms. `x5c` is a
    ///   separate row and does not satisfy it.
    ///
    /// Only [`ChainWithThumbprint`](Self::ChainWithThumbprint) has both, which
    /// is why it is the form to use and why
    /// [`chain_of_der`](Self::chain_of_der) can only produce it.
    ///
    /// # Why this is a method and not a comment
    ///
    /// The requirement lives in a **Regulation**, not in the ETSI document this
    /// module is otherwise written against. Someone checking this code against
    /// the standard alone would find `Thumbprint` perfectly conformant and have
    /// no reason to look further. A named property is what survives that reader.
    ///
    /// It says nothing about whether the certificate is any good, whether the
    /// seal is qualified, or whether it validates — only whether the format is
    /// the one Annex I lists.
    ///
    /// # 🚨 The old predicate checked the variant alone
    ///
    /// This was `matches!(self, Self::ChainWithThumbprint { .. })` — the variant
    /// and nothing else. [`chain_of_der`](Self::chain_of_der) cannot build an
    /// empty one, but the variant's fields are public, so
    /// `ChainWithThumbprint { chain: vec![], thumbprint: String::new() }` is a
    /// value any caller can make — and it answered `true`.
    ///
    /// Both legs above are *presence* requirements: Annex I says `x5c` "shall be
    /// present", and Table 1 wants a digest reference with cardinality 1. An
    /// empty chain or empty thumbprint meets neither requirement. The previous
    /// predicate caught the empty chain but missed the empty thumbprint; the
    /// structural checks below now reject both before a caller relies on its
    /// answer.
    ///
    /// The predicate checks the encoded chain values and verifies that the
    /// thumbprint is the SHA-256 digest of the first certificate. It does not
    /// parse certificates or establish trust; [`JadesHeader::to_json_bytes`]
    /// applies the same structural checks before writing the header.
    #[must_use]
    pub fn is_eu_recognised_profile(&self) -> bool {
        match self {
            Self::ChainWithThumbprint { chain, thumbprint } => {
                let Ok(decoded_chain) = validate_certificate_chain(chain) else {
                    return false;
                };
                if validate_thumbprint(thumbprint).is_err() {
                    return false;
                }
                Self::thumbprint_of_der(&decoded_chain[0]) == Self::Thumbprint(thumbprint.clone())
            }
            _ => false,
        }
    }

    /// Compute an `x5t#S256` thumbprint from a DER-encoded certificate.
    ///
    /// The digest is over the DER bytes, base64url-encoded without padding, per
    /// RFC 7515 clause 4.1.8.
    #[must_use]
    pub fn thumbprint_of_der(der: &[u8]) -> Self {
        let digest = Sha256::digest(der);
        Self::Thumbprint(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest))
    }

    /// Both parameters, derived from the DER of the chain.
    ///
    /// The signing certificate is the first entry, per RFC 7515 clause 4.1.6,
    /// and the thumbprint is taken over it.
    ///
    /// # Errors
    ///
    /// [`JadesError::EmptyCertificateChain`] for an empty chain, or
    /// [`JadesError::InvalidCertificateEncoding`] for any empty DER value.
    pub fn chain_of_der(chain: &[Vec<u8>]) -> Result<Self, JadesError> {
        let signing = chain.first().ok_or(JadesError::EmptyCertificateChain)?;
        if let Some(index) = chain.iter().position(Vec::is_empty) {
            return Err(JadesError::InvalidCertificateEncoding { index });
        }
        let thumbprint =
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(signing));
        Ok(Self::ChainWithThumbprint {
            chain: chain
                .iter()
                .map(|der| base64::engine::general_purpose::STANDARD.encode(der))
                .collect(),
            thumbprint,
        })
    }

    fn insert_into(&self, map: &mut Map<String, Value>) -> Result<(), JadesError> {
        let chain_value =
            |chain: &Vec<String>| Value::Array(chain.iter().cloned().map(Value::String).collect());
        match self {
            Self::Thumbprint(t) => {
                validate_thumbprint(t)?;
                map.insert("x5t#S256".to_owned(), Value::String(t.clone()));
                Ok(())
            }
            Self::Chain(chain) | Self::ChainWithThumbprint { chain, .. } if chain.is_empty() => {
                Err(JadesError::EmptyCertificateChain)
            }
            // The same rule for the other half. An `x5t#S256` serialised as `""`
            // is a header parameter that is present and references nothing, and
            // letting it through would leave this in step with
            // `is_eu_recognised_profile` in one direction only: the predicate
            // would say no while the serialiser wrote the header anyway.
            Self::ChainWithThumbprint { thumbprint, .. } if thumbprint.is_empty() => {
                Err(JadesError::EmptyThumbprint)
            }
            Self::Chain(chain) => {
                validate_certificate_chain(chain)?;
                map.insert("x5c".to_owned(), chain_value(chain));
                Ok(())
            }
            Self::ChainWithThumbprint { chain, thumbprint } => {
                let decoded_chain = validate_certificate_chain(chain)?;
                validate_thumbprint(thumbprint)?;
                // The guard above leaves `chain` non-empty, so `chain[0]` is the
                // signing certificate.
                if Self::thumbprint_of_der(&decoded_chain[0])
                    != Self::Thumbprint(thumbprint.clone())
                {
                    return Err(JadesError::ThumbprintMismatch);
                }
                map.insert("x5c".to_owned(), chain_value(chain));
                map.insert("x5t#S256".to_owned(), Value::String(thumbprint.clone()));
                Ok(())
            }
        }
    }
}

pub(crate) fn validate_certificate_chain(chain: &[String]) -> Result<Vec<Vec<u8>>, JadesError> {
    let mut decoded_chain = Vec::with_capacity(chain.len());
    for (index, certificate) in chain.iter().enumerate() {
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(certificate)
            .map_err(|_| JadesError::InvalidCertificateEncoding { index })?;
        if decoded.is_empty() {
            return Err(JadesError::InvalidCertificateEncoding { index });
        }
        decoded_chain.push(decoded);
    }
    if decoded_chain.is_empty() {
        return Err(JadesError::EmptyCertificateChain);
    }
    Ok(decoded_chain)
}

pub(crate) fn validate_thumbprint(thumbprint: &str) -> Result<(), JadesError> {
    if thumbprint.is_empty() {
        return Err(JadesError::EmptyThumbprint);
    }
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(thumbprint)
        .map_err(|_| JadesError::InvalidThumbprintEncoding)?;
    if decoded.len() != 32
        || base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(decoded) != thumbprint
    {
        return Err(JadesError::InvalidThumbprintEncoding);
    }
    Ok(())
}

/// How the components of the `etsiU` array are incorporated, ETSI TS 119 182-1 clause 5.3.1.
///
/// All of them are incorporated one way: the array "shall not contain JSON values in
/// clear in some positions, and base64url encoded unsigned JSON values in others". The
/// choice decides what an archive time-stamp hashes (clauses 5.3.6.2.3 and 5.3.6.2.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtsiUEncoding {
    /// Keep each `etsiU` component as a JSON object. An archive time-stamp then covers each
    /// component's RFC 8785 canonical bytes (clause 5.3.6.2.4), and no external validator is
    /// known to check that: DSS 6.5.2 does not canonicalize, and reads such an `arcTst` as a hash
    /// failure. Only this crate's tests check it, against a second RFC 8785 implementation.
    /// Prefer [`Self::Base64Url`] unless a relying party is known to canonicalize.
    ClearJson,
    /// Serialize each component as compact JSON and Base64url-encode its bytes.
    Base64Url,
}

/// Ordered ETSI unsigned components carried in the JWS unprotected header.
///
/// ETSI TS 119 182-1 represents these as one-property objects in the `etsiU`
/// array, or as Base64url-encoded one-property objects. Keeping the collection
/// open lets callers add later-level components such as validation material and
/// archive time-stamps without changing the protected [`JadesHeader`].
///
/// This is the lower-level model: it checks no rule of Table 1. A signature built from
/// one with `PreparedJades::assemble_with_unprotected_header` is not at a stage this
/// crate can augment until it is read back with `JadesSignature::restore`, which does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JadesUnprotectedHeader {
    components: Vec<Map<String, Value>>,
    encoded_components: Vec<Option<String>>,
    encoding: EtsiUEncoding,
}

impl JadesUnprotectedHeader {
    /// Start an `etsiU` array with one component, incorporated as clear JSON. The builders
    /// default to Base64url instead, the form an independent validator (DSS) is checked
    /// against; see [`EtsiUEncoding::ClearJson`].
    #[must_use]
    pub fn new(parameter: impl Into<String>, value: Value) -> Self {
        Self::new_with_encoding(parameter, value, EtsiUEncoding::ClearJson)
    }

    /// Start an `etsiU` array with an explicit component encoding.
    #[must_use]
    pub fn new_with_encoding(
        parameter: impl Into<String>,
        value: Value,
        encoding: EtsiUEncoding,
    ) -> Self {
        let mut component = Map::new();
        component.insert(parameter.into(), value);
        Self {
            components: vec![component],
            encoded_components: vec![None],
            encoding,
        }
    }

    pub(crate) fn from_serialized_components(
        components: Vec<Map<String, Value>>,
        encoded_components: Vec<Option<String>>,
        encoding: EtsiUEncoding,
    ) -> Self {
        Self {
            components,
            encoded_components,
            encoding,
        }
    }

    /// Append an ordered component to the `etsiU` array. Repeated component
    /// names are permitted, as later-level signatures can carry multiple
    /// archive time-stamps.
    pub fn push(&mut self, parameter: impl Into<String>, value: Value) {
        let mut component = Map::new();
        component.insert(parameter.into(), value);
        self.components.push(component);
        self.encoded_components.push(None);
    }

    pub(crate) fn insert(&mut self, index: usize, parameter: impl Into<String>, value: Value) {
        let mut component = Map::new();
        component.insert(parameter.into(), value);
        self.components.insert(index, component);
        self.encoded_components.insert(index, None);
    }

    pub(crate) fn index_of(&self, parameter: &str) -> Option<usize> {
        self.components
            .iter()
            .position(|component| component.contains_key(parameter))
    }

    pub(crate) fn count_of(&self, parameter: &str) -> usize {
        self.components
            .iter()
            .filter(|component| component.contains_key(parameter))
            .count()
    }

    pub(crate) fn components(&self) -> &[Map<String, Value>] {
        &self.components
    }

    pub(crate) const fn encoding(&self) -> EtsiUEncoding {
        self.encoding
    }

    /// The Base64url form of component `index`: the string it was restored from, as it
    /// was written, or else the unpadded base64url of its compact JSON.
    ///
    /// The one place a component becomes a string. The serialization carries what this
    /// returns and the archive time-stamp hashes what this returns, so the two cannot
    /// differ.
    pub(crate) fn base64url_component(&self, index: usize) -> Result<String, serde_json::Error> {
        if let Some(Some(encoded)) = self.encoded_components.get(index) {
            return Ok(encoded.clone());
        }
        let Some(component) = self.components.get(index) else {
            return Err(serde::ser::Error::custom(
                "no etsiU component at that index",
            ));
        };
        serde_json::to_vec(component)
            .map(|bytes| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
    }

    pub(crate) fn to_json_value(&self) -> Result<Value, serde_json::Error> {
        let mut header = Map::new();
        let components = match self.encoding {
            EtsiUEncoding::ClearJson => self
                .components
                .iter()
                .cloned()
                .map(Value::Object)
                .collect::<Vec<_>>(),
            EtsiUEncoding::Base64Url => (0..self.components.len())
                .map(|index| self.base64url_component(index).map(Value::String))
                .collect::<Result<Vec<_>, _>>()?,
        };
        header.insert("etsiU".to_owned(), Value::Array(components));
        Ok(Value::Object(header))
    }
}

/// A JAdES-B-B protected header for an **attached** payload.
///
/// # What the standard requires, and what it deliberately does not
///
/// From Table 1 (Requirements for JAdES-B-B … signatures) and the clauses it
/// references:
///
/// | Parameter | B-B | Why |
/// |---|---|---|
/// | `alg` | **shall be present** | cardinality 1 |
/// | claimed signing time | **shall be provided** | via `iat` — see below |
/// | certificate reference | **cardinality 1** | one of `x5t#S256`/`x5c`/`sigX5ts`/`x5t#o`, clause 5.1.7 |
/// | `cty` | conditioned | content type of the payload |
/// | `crit` | conditioned | **only** required when `sigD` is present |
/// | `sigD` | may be present | *"shall not appear in JAdES signatures whose JWS Payload is attached"* |
///
/// **`iat`, not `sigT`.** Clause 5.1.11: *"Starting at 2025-07-15T00:00:00Z,
/// this header parameter shall be incorporated in new JAdES signatures."* That
/// date has passed, so `iat` is mandatory and `sigT` is the legacy spelling.
/// Its value is an integer number of seconds and *"shall not contain fractions
/// of seconds"*.
///
/// **No `crit`, and that is correct.** V1.1.1 required every JAdES signed
/// header parameter to be named in `crit`. V1.2.1 **suppressed** that rule —
/// clause 5.1.9 NOTE 1 says it was *"qualifying it as problematic because it
/// could not be properly managed by plane JWS processing applications"*, and
/// that with the change *"any JAdES signature that does not incorporate the
/// `sigD` header parameter can be (partly) processed by a plane JWS processing
/// application"*.
///
/// Since an attached payload forbids `sigD`, and `sigD` is the only thing that
/// forces `crit`, a JAdES-B-B signature built here carries no `crit` and stays
/// readable by any RFC 7515 library. That is a property worth keeping: it means
/// the same artefact serves a verifier that understands AdES and one that only
/// understands JWS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JadesHeader {
    /// JOSE `alg`, e.g. `"EdDSA"` or `"RS256"`. Whatever the signing key uses.
    pub alg: String,
    /// Claimed signing time as whole seconds since the Unix epoch.
    pub iat: i64,
    /// How the signing certificate is identified.
    pub certificate: CertificateRef,
    /// `cty` — the payload's content type, when it needs stating.
    pub content_type: Option<String>,
}

impl JadesHeader {
    /// Build a header, claiming *now* as the signing time.
    ///
    /// Infallible: `timestamp()` yields whole seconds, which is exactly what
    /// clause 5.1.11 asks for, and a `CertificateRef` is required by the
    /// signature rather than checked for.
    #[must_use]
    pub fn now(alg: impl Into<String>, certificate: CertificateRef) -> Self {
        Self {
            alg: alg.into(),
            iat: chrono::Utc::now().timestamp(),
            certificate,
            content_type: None,
        }
    }

    /// Set the `cty` content type.
    #[must_use]
    pub fn with_content_type(mut self, cty: impl Into<String>) -> Self {
        self.content_type = Some(cty.into());
        self
    }

    /// Serialise to the exact JSON bytes that will be base64url-encoded and
    /// signed.
    ///
    /// # On key order
    ///
    /// These bytes are covered by the signature, so order matters: two
    /// serialisations differing only in key order are two different signing
    /// inputs. Without `serde_json`'s `preserve_order` feature a `Map` is a
    /// `BTreeMap`, so the output is **sorted**, not insertion-ordered.
    ///
    /// Sorted is fine — JWS places no constraint on header key order, and
    /// determinism is what actually matters. But the guarantee this module
    /// relies on is stronger and does not depend on the feature at all:
    /// [`super::prepare`] encodes the header **once** and
    /// [`super::PreparedJades`] retains the encoded segment, so what is
    /// assembled is byte-identical to what was signed even if a future feature
    /// unification changed the ordering underneath. Nothing recomputes a header
    /// and compares.
    ///
    /// # Errors
    ///
    /// Returns [`JadesError::EmptyAlgorithm`] or [`JadesError::EmptyContentType`]
    /// when a supplied header value is blank, and propagates
    /// [`CertificateRef`] validation.
    pub fn to_json_bytes(&self) -> Result<Vec<u8>, JadesError> {
        if self.alg.trim().is_empty() {
            return Err(JadesError::EmptyAlgorithm);
        }
        if !is_digital_signature_algorithm(&self.alg) {
            return Err(JadesError::NotADigitalSignatureAlgorithm {
                alg: self.alg.clone(),
            });
        }
        let mut map = Map::new();
        map.insert("alg".to_owned(), Value::String(self.alg.clone()));
        if let Some(cty) = &self.content_type {
            if cty.trim().is_empty() {
                return Err(JadesError::EmptyContentType);
            }
            map.insert("cty".to_owned(), Value::String(cty.clone()));
        }
        self.certificate.insert_into(&mut map)?;
        map.insert("iat".to_owned(), Value::Number(self.iat.into()));

        serde_json::to_vec(&Value::Object(map)).map_err(|_| JadesError::Serialization)
    }
}
