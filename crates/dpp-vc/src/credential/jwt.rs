//! The signed envelope an access credential travels in: **VC-JWT**.
//!
//! A [`DppAccessCredential`] on its own is an unauthenticated document. Its
//! `issuer` is a string whoever produced it chose, so every check built on that
//! string — trust-registry lookups above all — means nothing until a signature
//! has been verified. Trust checking without signature verification is
//! decorative.
//!
//! # The wire format
//!
//! The credential travels as a **compact JWS** whose payload is the RFC 8785
//! (JCS) canonical form of the credential JSON. The credential model itself is
//! untouched: the envelope is external, and there is no `proof` member.
//!
//! - `alg` is the signing key's algorithm: `EdDSA` for an Ed25519 key, `ES256`,
//!   `ES384` or `ES512` for a P-256, P-384 or P-521 key. `none` is rejected, and the
//!   algorithm is bound to the key record rather than read from the attacker-supplied
//!   header. `authenticate_access_credential` also accepts `Ed25519`, the RFC 9864 name
//!   for the same operation, but only where the resolved JWK declares no `alg` or
//!   declares `Ed25519` itself (`resolve_verification_key`). The JWK this crate
//!   publishes declares `EdDSA`, so a token that names `Ed25519` is refused against a
//!   document this crate builds.
//! - `kid` is the absolute DID URL of the signing key's verification method in the
//!   issuer's `did:web` document: the issuer's DID, then `#`, then the key's
//!   thumbprint URI. It is required, and it is stable across rotation.
//! - `typ` is `vc+jwt` and `cty` is `vc`, as VC-JOSE-COSE asks. A verifier
//!   requires the `typ`, so a token of another kind signed by the same key, a
//!   passport proof or an SD-JWT VC, is not taken for a credential: the explicit
//!   typing RFC 8725 §3.11 recommends. A `cty`, when present, must say `vc`.
//! - The payload is JCS-canonical, so one document has one byte sequence and a
//!   verifier never has to re-serialise anything to check a signature.
//!
//! # Why this rather than an embedded proof
//!
//! W3C Data Integrity would make the credential self-contained, which is the
//! obvious alternative. Four reasons went the other way, recorded here because a
//! wire format binds every issuer that ever produces one:
//!
//! 1. It reuses the verification path this workspace already has:
//!    issuer DID document → `resolve_verification_key` → `verify_jws`.
//! 2. One canonicalisation scheme. A second would be a permanent review burden
//!    on the most security-sensitive code here, for no gain a verifier can use.
//! 3. Header-safe by construction: base64url, so it survives an HTTP header
//!    without escaping.
//! 4. It is the cheaper thing to change *from*. The ESPR Art. 11 credential
//!    implementing acts are unadopted, so this may need revisiting, and only the
//!    unwrap step would change rather than the credential model.
//!
//! # Order of operations
//!
//! [`authenticate_access_credential`] establishes only that the document is
//! authentic: signed by a key the claimed issuer publishes. It deliberately does
//! **not** check the validity window, the trust registry, or revocation. Those
//! belong to the composed verifiers this module sits beside
//! (`verify_credential_with_revocation_and_trust` and its siblings), and running
//! them first
//! would mean acting on attacker-chosen fields — fetching a status list from a
//! URL inside an unauthenticated document, above all.

use dpp_crypto::jws::JwsError;
use dpp_crypto::jws::signer;
use dpp_crypto::jws::verifier::{extract_kid_from_jws, resolve_verification_key, verify_jws};
use dpp_crypto::keystore::KeyBackend;

use super::types::DppAccessCredential;
use super::verify::{MalformedCredentialReason, VerificationResult};
use crate::common::media_type::{self, TypeRefusal};

/// The `typ` of a VC-JWT, and the `cty` naming what it carries (VC-JOSE-COSE).
const TYP: &str = "vc+jwt";
const CTY: &str = "vc";

/// Sign a credential into its VC-JWT wire form, using `key_id` from `store`.
///
/// The payload is the JCS canonical form of `credential`, applied by
/// [`signer::sign_typed_with`], so an issuer cannot accidentally sign a differently
/// ordered serialisation of the same document. The header carries
/// `typ: vc+jwt` and `cty: vc`.
///
/// # Who should call this
///
/// Issuing an access credential is an **authority's** act, not a node's: the
/// signature says "this issuer vouches that the holder occupies this role". A
/// node signing its own access credentials has attested nothing to anyone. This
/// helper exists so that an issuer building on this crate produces the bytes a
/// verifier expects — not to suggest that issuing is a node's job.
///
/// # The `kid`
///
/// The credential has no `iss` claim, so the token's `kid` has to be the absolute
/// URL of the verification method (VC-JOSE-COSE, key discovery by `kid`). It is
/// the credential's `issuer`, which is the issuer's DID, followed by the signing
/// key's thumbprint URI. That is the identifier [`build_did_document`] gives the
/// key, so it resolves in the issuer's document for as long as the key is in it.
/// The key is loaded once and both the `kid` and the signature come from it, so a
/// credential signed while the key rotates names the key that signed it.
///
/// # Errors
/// Fails if `key_id` names no key or the key store cannot load it, propagates
/// signing failures from [`signer::sign_typed_with`], and fails if the credential
/// cannot be serialised to JSON.
///
/// [`build_did_document`]: crate::did_builder::build_did_document
pub fn sign_access_credential(
    credential: &DppAccessCredential,
    store: &dyn KeyBackend,
    key_id: &str,
) -> anyhow::Result<String> {
    let payload = serde_json::to_value(credential)?;
    // Loaded once: the `kid` and the signature come from the same key, so a
    // rotation cannot come between them.
    let key = store.load_key(key_id)?;
    let kid = format!(
        "{}#{}",
        credential.issuer,
        key.public_key().thumbprint_uri()
    );
    signer::sign_typed_with(&key, &payload, &kid, Some(TYP), Some(CTY))
}

/// The refusal, if the protected header does not type the token as a VC-JWT:
/// `typ` must be present and name `vc+jwt`, and a `cty`, if present, must name
/// `vc`.
fn header_type_refusal(jws: &str) -> Option<String> {
    Some(match media_type::header_type_refusal(jws, TYP, CTY)? {
        TypeRefusal::Unreadable => "the protected header is unreadable".to_owned(),
        TypeRefusal::Typ { found } => format!(
            "the token's typ is {}, not {TYP}",
            found.unwrap_or_else(|| "absent".to_owned())
        ),
        TypeRefusal::Cty { found } => format!("the token's cty is {found}, not {CTY}"),
    })
}

/// Why a VC-JWT was not authenticated: one variant per thing an issuer would go
/// and fix.
///
/// [`authenticate_access_credential`] reports these as a
/// [`VerificationResult`] that carries this type, so a caller that wants to tell
/// a presenter *what is wrong* matches on the variant rather than on text. The
/// text of two of them names the `kid` and the document, both of which the
/// presenter chose. A caller that shows its own sentence per variant needs
/// neither: the specifics are in fields it can leave out of what it says.
///
/// [`Display`](std::fmt::Display) is the prose
/// [`authenticate_access_credential`] has always carried, so the two functions
/// agree on it, and [`into_verification_result`](Self::into_verification_result)
/// is the mapping that function applies.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum AuthenticationFailure {
    /// The token is not a compact JWS: it has no payload segment.
    #[error("not a compact JWS")]
    NotACompactJws,
    /// The issuer's DID document publishes no key the token's `kid` names, or
    /// the document is for a different DID than the `kid` is.
    ///
    /// Every token signed before keys were named by thumbprint ends here: its
    /// `kid` is a bare fingerprint, which no document names.
    ///
    /// Both fields are `None` when the token or the document does not carry
    /// one, so a missing `kid` is not mistaken for one that is spelled
    /// `(none)`. Only [`Display`](std::fmt::Display) writes the placeholders.
    #[error(
        "the DID document for {} publishes no key matching kid {}",
        .document.as_deref().unwrap_or("(no id)"),
        .kid.as_deref().unwrap_or("(none)")
    )]
    NoMatchingKey {
        /// The `id` of the document that was checked, if it has one.
        document: Option<String>,
        /// The `kid` the token carries, if it carries one.
        kid: Option<String>,
    },
    /// A key matched and the signature does not verify against it.
    #[error("signature did not verify against the issuer's published key")]
    SignatureDoesNotVerify,
    /// The token could not be verified at all: an unreadable protected header,
    /// an algorithm the verifier does not accept, or a malformed signature.
    #[error("{reason}")]
    Unverifiable {
        /// What the verifier reported.
        reason: String,
    },
    /// The signature is the issuer's, and the token is not typed as a VC-JWT:
    /// `typ` is absent or names something else, or `cty` does.
    ///
    /// A signature of another kind by the same key, a passport proof or an
    /// SD-JWT VC, is authentic and still not a credential.
    #[error("{reason}")]
    NotTypedAsCredential {
        /// Which header member failed, and what it said.
        reason: String,
    },
    /// The payload is not a credential: not base64url, or not the document.
    #[error("{reason}")]
    MalformedPayload {
        /// What was wrong with it.
        reason: String,
    },
    /// The payload carries a JWT claim that limits when or by whom the token may be
    /// accepted, `exp`, `nbf` or `aud`, and this verification evaluates none of them.
    ///
    /// An access credential states its validity in `validFrom` and `validUntil`, and
    /// [`sign_access_credential`] writes no such claim. An issuer that adds one means
    /// it, so the token is refused rather than accepted beyond the limit.
    #[error("the payload carries `{claim}`, a limit this verification does not evaluate")]
    UnevaluatedClaim {
        /// The claim's name.
        claim: &'static str,
    },
    /// The credential names an issuer other than the DID document it was
    /// checked against.
    #[error(
        "credential names issuer {claimed} but was checked against the DID document for {document}"
    )]
    IssuerMismatch {
        /// The issuer the credential claims.
        claimed: String,
        /// The `id` of the document it was checked against.
        document: String,
    },
}

impl AuthenticationFailure {
    /// The [`VerificationResult`] [`authenticate_access_credential`] reports this
    /// as: a payload that is not a credential is
    /// [`MalformedCredential`](VerificationResult::MalformedCredential), and
    /// every other refusal is
    /// [`InvalidSignature`](VerificationResult::InvalidSignature).
    #[must_use]
    pub fn into_verification_result(self) -> VerificationResult {
        match self {
            Self::MalformedPayload { reason } => VerificationResult::MalformedCredential(
                MalformedCredentialReason::UnreadablePayload { reason },
            ),
            other => VerificationResult::InvalidSignature(other),
        }
    }
}

/// The JWT claims that limit a token (RFC 7519 §4.1.3 to §4.1.5), read only to see
/// whether they are there.
#[derive(serde::Deserialize)]
struct LimitingClaims {
    exp: Option<serde::de::IgnoredAny>,
    nbf: Option<serde::de::IgnoredAny>,
    aud: Option<serde::de::IgnoredAny>,
}

/// Authenticate a VC-JWT and return the credential it carries.
///
/// Establishes exactly one thing: the document was signed by a key published in
/// `issuer_did_document`, and it names that document's subject as its issuer.
/// Everything else is a separate step, deliberately.
///
/// `issuer_did_document` is a parameter rather than something this function
/// fetches, because resolving a DID is network I/O and this crate performs none.
/// The caller resolves it and **must resolve it from the credential's own
/// `issuer` value**. This function re-checks that binding against the document
/// it was handed, so a caller that resolves the wrong document is refused rather
/// than silently trusted.
///
/// This is [`authenticate_access_credential_with_reason`] with the refusal
/// folded into a [`VerificationResult`], for a caller that goes on to compose it
/// with the other verifiers. A caller that wants to say *why* uses that one.
///
/// # Errors
/// [`VerificationResult::InvalidSignature`] when the JWS is malformed, no key in
/// the document matches, the signature does not verify, the header does not type
/// the token as a VC-JWT, or the document belongs to a different issuer than the
/// credential claims.
/// [`VerificationResult::MalformedCredential`] when the payload is not a
/// credential.
pub fn authenticate_access_credential(
    jws: &str,
    issuer_did_document: &serde_json::Value,
) -> Result<DppAccessCredential, VerificationResult> {
    authenticate_access_credential_with_reason(jws, issuer_did_document)
        .map_err(AuthenticationFailure::into_verification_result)
}

/// [`authenticate_access_credential`], refusing with the reason as a type.
///
/// The same checks in the same order; the difference is only what a refusal
/// carries. Each [`AuthenticationFailure`] is something an issuer would fix, so a
/// caller can answer a presenter with a sentence per variant instead of one for
/// all of them, and without repeating the `kid` or the document, which the
/// presenter chose.
///
/// # Errors
/// An [`AuthenticationFailure`] naming the first check the token failed.
pub fn authenticate_access_credential_with_reason(
    jws: &str,
    issuer_did_document: &serde_json::Value,
) -> Result<DppAccessCredential, AuthenticationFailure> {
    use base64::Engine as _;

    // The key the JWS names. A token that names none is refused, not verified
    // against a key chosen for it. The refusal says which document was checked
    // and what was looked for, since a document for another DID fails here.
    let key = resolve_verification_key(issuer_did_document, jws).ok_or_else(|| {
        AuthenticationFailure::NoMatchingKey {
            document: issuer_did_document
                .get("id")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            kid: extract_kid_from_jws(jws),
        }
    })?;

    match verify_jws(jws, &key) {
        Ok(()) => {}
        Err(JwsError::SignatureDoesNotVerify) => {
            return Err(AuthenticationFailure::SignatureDoesNotVerify);
        }
        Err(e) => {
            return Err(AuthenticationFailure::Unverifiable {
                reason: e.to_string(),
            });
        }
    }

    // Read once the header is known to be the issuer's. A signature of any other
    // kind by the same key is authentic and still not a credential.
    if let Some(reason) = header_type_refusal(jws) {
        return Err(AuthenticationFailure::NotTypedAsCredential { reason });
    }

    let payload = jws
        .split('.')
        .nth(1)
        .ok_or(AuthenticationFailure::NotACompactJws)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|e| AuthenticationFailure::MalformedPayload {
            reason: format!("payload is not base64url: {e}"),
        })?;
    let not_a_credential = |e: serde_json::Error| AuthenticationFailure::MalformedPayload {
        reason: format!("payload is not a credential: {e}"),
    };
    let credential: DppAccessCredential =
        serde_json::from_slice(&bytes).map_err(not_a_credential)?;

    // `DppAccessCredential` has no member for these, so reading it drops them.
    let limits: LimitingClaims = serde_json::from_slice(&bytes).map_err(not_a_credential)?;
    for (claim, value) in [
        ("exp", limits.exp),
        ("nbf", limits.nbf),
        ("aud", limits.aud),
    ] {
        if value.is_some() {
            return Err(AuthenticationFailure::UnevaluatedClaim { claim });
        }
    }

    // Bind the credential to the document it was checked against. Without this, a
    // caller that resolved the wrong DID — or was handed one — would accept a
    // credential signed by an issuer it never names, and the trust registry would
    // then be consulted about the *claimed* issuer rather than the one that
    // actually signed.
    let document_subject = issuer_did_document
        .get("id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if document_subject != credential.issuer {
        return Err(AuthenticationFailure::IssuerMismatch {
            claimed: credential.issuer,
            document: document_subject.to_owned(),
        });
    }

    Ok(credential)
}
