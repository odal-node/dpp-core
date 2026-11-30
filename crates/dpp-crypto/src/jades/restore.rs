//! What restoring a serialized JAdES signature checks, so that a later stage can be built
//! on it.
//!
//! Restoration reads a signature this process did not make, or made before it restarted,
//! and the next stage (B-LT evidence, an archive time-stamp) is built on what it finds. So
//! it holds the signature to the rules of ETSI TS 119 182-1 that stage depends on: the
//! protected header of a baseline signature (clauses 5.1 and 6.3, Table 1), the
//! components of the `etsiU` array (clauses 5.3.1 to 5.3.6 and Table 1), and the shape of
//! the time-stamp containers (clause 5.4.3.3).
//!
//! It checks structure, and only structure. No signature, time-stamp token, certificate or
//! revocation value is verified here.

use base64::Engine;
use serde_json::{Map, Value};

use super::builder::{B64, B64_STANDARD, JadesSignatureLevel};
use super::error::JadesRestoreError;
use super::header::{
    CertificateRef, EtsiUEncoding, is_digital_signature_algorithm, validate_certificate_chain,
    validate_thumbprint,
};
use super::timestamp::is_time_stamp_token;
use crate::jws::verifier::parse_unique_json;

/// Components ETSI TS 119 182-1 Table 1 forbids at B-LT and B-LTA, and discourages at B-T
/// because a signature carrying them cannot reach a higher level without losing them.
/// They hold references to validation material, where B-LT holds the material.
const REFERENCE_COMPONENTS: [&str; 6] = ["xRefs", "axRefs", "rRefs", "arRefs", "sigRTst", "rfsTst"];

/// Components Table 1 gives cardinality "0 or 1" at B-LT and B-LTA.
const AT_MOST_ONCE_COMPONENTS: [&str; 4] = ["xVals", "rVals", "axVals", "arVals"];

/// Components that carry validation material for the signature or its time-stamps.
const EVIDENCE_COMPONENTS: [&str; 6] =
    ["xVals", "rVals", "axVals", "arVals", "anyValData", "tstVD"];

/// The header parameters that name the signing certificate. A JAdES signature "shall have
/// at least one of" them in its protected header (clause 5.1.7).
const CERTIFICATE_REFERENCES: [&str; 4] = ["x5t#S256", "x5c", "sigX5ts", "x5t#o"];

pub(super) fn is_canonical_base64url(value: &str) -> bool {
    B64.decode(value)
        .is_ok_and(|decoded| B64.encode(decoded) == value)
}

/// Hold the protected header to what a baseline signature has, and refuse what the next
/// stage cannot be built on.
///
/// **What it must have** (clauses 5.1.2, 5.1.7 and 5.1.11, Table 1): an `alg` naming a digital
/// signature algorithm, one of the four certificate references, and a claimed signing time,
/// `iat` as an integer number of seconds or the legacy `sigT`. A signature without them is
/// not JAdES-B-B, and a B-T, B-LT or B-LTA built on it would not be baseline either.
///
/// **What it must not have.** `x5t`, which clause 5.1.6 says a JAdES signature shall not
/// contain. `adoTst`, whose validation data clause 5.3.6.1 puts at the beginning of `etsiU`,
/// a place `JadesLongTermEvidence` has no way to fill. And the parameters that change the
/// input of an archive time-stamp: clause 5.3.6.2.3 starts it with the payload, and says
/// which payload: the base64url-encoded one, unless `b64` is `false` (the raw payload) or
/// `sigD` is present (the bytes the `sigD` parameters select). `crit` is what `sigD` and
/// `b64: false` require alongside them. This crate builds the first form only, and a
/// signature in either of the others would be renewed over bytes no validator reconstructs.
pub(super) fn validate_protected_header(protected_b64: &str) -> Result<(), JadesRestoreError> {
    let header = B64
        .decode(protected_b64)
        .ok()
        .and_then(|bytes| parse_unique_json(&bytes))
        .and_then(|value| match value {
            Value::Object(header) => Some(header),
            _ => None,
        })
        .ok_or(JadesRestoreError::InvalidSerialization)?;
    for name in ["sigD", "crit", "adoTst", "x5t"] {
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

    if !header
        .get("alg")
        .and_then(Value::as_str)
        .is_some_and(|alg| !alg.trim().is_empty() && is_digital_signature_algorithm(alg))
    {
        return Err(JadesRestoreError::InvalidAlgorithm);
    }
    if !CERTIFICATE_REFERENCES
        .iter()
        .any(|name| header.contains_key(*name))
    {
        return Err(JadesRestoreError::MissingCertificateReference);
    }
    validate_certificate_references(&header)?;
    match (header.get("iat"), header.get("sigT")) {
        (None, None) => Err(JadesRestoreError::MissingSigningTime),
        (Some(iat), _) if !(iat.is_i64() || iat.is_u64()) => {
            Err(JadesRestoreError::InvalidSigningTime)
        }
        (_, Some(sig_t)) if !is_whole_second_utc(sig_t) => {
            Err(JadesRestoreError::InvalidSigningTime)
        }
        _ => Ok(()),
    }
}

/// The certificate references that are present hold what the builder would have written: a
/// non-empty `x5c` of base64 DER, an `x5t#S256` that is a base64url SHA-256 and, beside an
/// `x5c`, is the digest of its first certificate (clause 5.1.7), and `x5t#o` and `sigX5ts`
/// entries that name an algorithm and carry a digest. Presence alone would let a header with
/// `"x5c": []` stand for a certificate reference.
fn validate_certificate_references(header: &Map<String, Value>) -> Result<(), JadesRestoreError> {
    let invalid = || JadesRestoreError::InvalidCertificateReference;
    let digest_reference = |value: &Value| {
        value.as_object().is_some_and(|reference| {
            reference.len() == 2
                && reference
                    .get("digAlg")
                    .and_then(Value::as_str)
                    .is_some_and(|alg| !alg.is_empty())
                && reference
                    .get("digVal")
                    .and_then(Value::as_str)
                    .is_some_and(|digest| !digest.is_empty() && is_canonical_base64url(digest))
        })
    };

    let chain = match header.get("x5c") {
        None => None,
        Some(Value::Array(items)) => {
            let certificates = items
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(invalid)?;
            Some(validate_certificate_chain(&certificates).map_err(|_| invalid())?)
        }
        Some(_) => return Err(invalid()),
    };
    if let Some(value) = header.get("x5t#S256") {
        let thumbprint = value.as_str().ok_or_else(invalid)?;
        validate_thumbprint(thumbprint).map_err(|_| invalid())?;
        if let Some(signing) = chain.as_ref().and_then(|chain| chain.first())
            && CertificateRef::thumbprint_of_der(signing)
                != CertificateRef::Thumbprint(thumbprint.to_owned())
        {
            return Err(invalid());
        }
    }
    if header
        .get("x5t#o")
        .is_some_and(|value| !digest_reference(value))
    {
        return Err(invalid());
    }
    if let Some(value) = header.get("sigX5ts") {
        // At least two references, the signing certificate's first (clause 5.2.2.3).
        let references = value.as_array().ok_or_else(invalid)?;
        if references.len() < 2 || !references.iter().all(digest_reference) {
            return Err(invalid());
        }
    }
    Ok(())
}

/// `sigT` (clause 5.2.1): an RFC 3339 date-time, in UTC, with no fraction of a second.
fn is_whole_second_utc(value: &Value) -> bool {
    value.as_str().is_some_and(|text| {
        text.ends_with('Z')
            && !text.contains('.')
            && chrono::DateTime::parse_from_rfc3339(text).is_ok()
    })
}

/// The structural rules of ETSI TS 119 182-1 Table 1 that a later stage is built on.
pub(super) fn validate_components(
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
pub(super) fn restored_level(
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
