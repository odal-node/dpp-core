//! `COSE_Sign1` (RFC 9052 §4.2): signing, and verification bound to the key.

use cbor4ii::core::utils::SliceReader;

use super::algorithm::{accepts_cose_alg, cose_alg};
use super::cbor::{self, Out, Reader};
use super::cwt::CwtClaims;
use super::error::CoseError;
use super::header::{self, Alg, Bucket, Media};
use crate::jws::{PublicKey, SignatureLengthError};
use crate::keystore::KeyEntry;

/// The CBOR tag of `COSE_Sign1` (RFC 9052 §4.2).
const SIGN1_TAG: u64 = 18;
/// The first byte of tag 18: major type 6, argument 18 (RFC 8949 §3.4).
const SIGN1_TAG_BYTE: u8 = 0xc0 | 18;
/// The context string of the `Sig_structure` of a `COSE_Sign1` (RFC 9052 §4.4).
const SIGNATURE1_CONTEXT: &str = "Signature1";

/// A content type or `typ` header value (RFC 9052 §3.1; RFC 9596 §2): a media type,
/// or an unsigned integer from the CoAP Content-Formats registry.
///
/// What a value must be is for the caller to judge, as RFC 9596 §2 leaves it to the
/// application.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ContentType {
    /// A media type as text, such as `application/vc`.
    Text(String),
    /// An identifier from the CoAP Content-Formats registry.
    CoapFormat(u64),
}

impl ContentType {
    /// The media type, when it is text.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::CoapFormat(_) => None,
        }
    }
}

impl From<Media<'_>> for ContentType {
    fn from(media: Media<'_>) -> Self {
        match media {
            Media::Text(text) => Self::Text(text.to_owned()),
            Media::Unsigned(id) => Self::CoapFormat(id),
        }
    }
}

/// A `COSE_Sign1` message whose signature verified, with the protected header values
/// a caller acts on.
///
/// Every value here comes from the **protected** header, which the signature covers.
/// A `kid` or content type that sits only in the unprotected header is not returned:
/// nothing authenticates it.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct VerifiedSign1 {
    /// The payload, which the signature covers.
    pub payload: Vec<u8>,
    /// The key identifier (`kid`, label 4), a hint for finding the key: RFC 9052
    /// §3.1 says it "is not a security-critical field".
    pub kid: Option<Vec<u8>>,
    /// The `typ` header parameter (label 16), which the caller compares with the type
    /// it expects.
    pub typ: Option<ContentType>,
    /// The content type of the payload (label 3), which the caller compares too.
    pub content_type: Option<ContentType>,
    /// The registered CWT claims of the CWT Claims header parameter (label 15), read from the
    /// protected header only (RFC 9597 §2). Empty when the message carries none.
    pub cwt_claims: CwtClaims,
}

/// Signs `payload` as a tagged `COSE_Sign1` under `key`'s own algorithm (EdDSA,
/// ES256, ES384 or ES512) and returns the encoded message.
///
/// - The protected header holds `alg` (the key's, RFC 9053 §2), the `content_type`
///   (label 3) and `typ` (label 16, RFC 9596) when given, and the `kid` (label 4),
///   in ascending label order. It is a byte string holding a map, and the
///   unprotected header is the empty map (RFC 9052 §3).
/// - The signature is over the `Sig_structure` of RFC 9052 §4.4 with an empty
///   external AAD, encoded as §9 requires.
/// - The signature is the fixed-length `R ‖ S` of RFC 9053 §2.1 for ECDSA, with `S`
///   in the lower half of its range, and RFC 8032's for Ed25519.
/// - The message is written tagged with 18 (RFC 9052 §4.2), the form the W3C
///   VC-JOSE-COSE test suite's inputs have.
///
/// **The `kid` is a parameter, with no default,** as it is for [`crate::jws::sign`]:
/// what it must be depends on how the message is verified.
///
/// # Errors
/// [`CoseError::KeyRevoked`] if `key` is revoked, and [`CoseError::Encode`], which
/// writing to memory does not raise.
pub fn sign_sign1(
    key: &KeyEntry,
    payload: &[u8],
    kid: &[u8],
    typ: Option<&str>,
    content_type: Option<&str>,
) -> Result<Vec<u8>, CoseError> {
    let protected = encode_protected(key, kid, typ, content_type)?;
    let signature = key.sign(&to_be_signed(&protected, payload)?)?;

    let mut out = Out::default();
    out.0.push(SIGN1_TAG_BYTE);
    cbor::put_array_header(&mut out, 4)?;
    cbor::put_bytes(&mut out, &protected)?;
    cbor::put_map_header(&mut out, 0)?;
    cbor::put_bytes(&mut out, payload)?;
    cbor::put_bytes(&mut out, &signature)?;
    Ok(out.0)
}

/// The protected header map, encoded: labels ascending, definite lengths, shortest
/// arguments.
fn encode_protected(
    key: &KeyEntry,
    kid: &[u8],
    typ: Option<&str>,
    content_type: Option<&str>,
) -> Result<Vec<u8>, CoseError> {
    let mut out = Out::default();
    cbor::put_map_header(
        &mut out,
        2 + usize::from(typ.is_some()) + usize::from(content_type.is_some()),
    )?;
    cbor::put(&mut out, 1_u8)?;
    cbor::put(&mut out, cose_alg(key.algorithm()))?;
    if let Some(content_type) = content_type {
        cbor::put(&mut out, 3_u8)?;
        cbor::put_text(&mut out, content_type)?;
    }
    cbor::put(&mut out, 4_u8)?;
    cbor::put_bytes(&mut out, kid)?;
    if let Some(typ) = typ {
        cbor::put(&mut out, 16_u8)?;
        cbor::put_text(&mut out, typ)?;
    }
    Ok(out.0)
}

/// The `Sig_structure` of a `COSE_Sign1`, which is what is signed (RFC 9052 §4.4): the
/// array `["Signature1", protected, h'', payload]`, the protected header as the
/// bytes it has in the message, and the external AAD empty.
///
/// It is encoded with definite lengths and the shortest length arguments, as
/// RFC 9052 §9 requires of this structure.
pub(super) fn to_be_signed(protected: &[u8], payload: &[u8]) -> Result<Vec<u8>, CoseError> {
    let mut out = Out::default();
    cbor::put_array_header(&mut out, 4)?;
    cbor::put_text(&mut out, SIGNATURE1_CONTEXT)?;
    cbor::put_bytes(&mut out, protected)?;
    cbor::put_bytes(&mut out, &[])?;
    cbor::put_bytes(&mut out, payload)?;
    Ok(out.0)
}

/// Verifies a `COSE_Sign1` message under `key` and returns its payload and protected
/// header values.
///
/// The message is read in the tagged form (tag 18) or the untagged one, which
/// RFC 9052 §4.2 says depends on context. It is refused unless **all** of these hold:
///
/// - it is one well-formed `COSE_Sign1` array of four items, with nothing after it,
///   and none of the arrays, maps and strings this crate reads in it has an indefinite
///   length (a value that is stepped over, below, may);
/// - in each header map, no label appears twice (RFC 9052 §3: "the message MUST be
///   rejected as malformed", compared as values, not as encodings), and every label
///   is an integer or a text string;
/// - no label is in both maps (RFC 9052 §3);
/// - neither header carries `crit`, which this crate does not understand, as the JWS
///   verifier does not (RFC 9052 §3.1);
/// - `typ` is not in the unprotected header (RFC 9596 §2), and nor is the CWT Claims header
///   parameter (RFC 9597 §1: nothing there is protected, so no claim may be used);
/// - the **protected** header carries `alg`, and it names the algorithm of `key`: the
///   value this crate writes ([`super::algorithm::cose_alg`]) or the fully specified
///   one RFC 9864 registers for it (see [`super::algorithm::accepts_cose_alg`]). The
///   key decides the algorithm and the header may only confirm it, so a header cannot
///   move a signature to another algorithm;
/// - the payload is a byte string, not `nil`: a detached payload (RFC 9052 §4.1) is
///   refused, because the credential is the payload;
/// - the signature is a byte string of the length of the key's algorithm, and is its
///   signature over the `Sig_structure` of RFC 9052 §4.4, built from the protected
///   header **as received**. A high-`S` ECDSA signature is accepted, as it is for a
///   JWS: it is lawful ECDSA, so nothing may use signature bytes as an identifier.
///
/// The CWT Claims header parameter (15) of the protected header is read as [`CwtClaims`]: a
/// map whose keys are each once, integers or text, and whose `iss`, `sub`, `aud`, `exp`, `nbf`
/// and `iat` have the types of RFC 8392 §4. Any other claim is stepped over (RFC 8392 §3).
///
/// Header parameters this crate does not know are ignored (RFC 9052 §3.1 leaves the
/// application to understand what it needs), and their values are stepped over
/// unread: integers, strings, arrays, maps and tags, of definite or indefinite
/// length, nested up to 256 levels, and the simple values `false`, `true`, `null` and
/// `undefined` and the floats. Any other simple value (RFC 8949 §3.3) is refused as
/// [`CoseError::Malformed`], and so is deeper nesting. Some items that RFC 8949
/// §3.2.3 does not call well formed, such as an indefinite-length string whose chunks
/// are not strings, are stepped over too, which is harmless only because a value
/// stepped over is never read.
///
/// # Errors
/// [`CoseError`], naming the first rule the message breaks.
pub fn verify_sign1(message: &[u8], key: &PublicKey) -> Result<VerifiedSign1, CoseError> {
    let Sign1Parts {
        protected_bytes,
        protected,
        payload,
        signature,
    } = read_parts(message)?;
    check_algorithm(&protected, key)?;

    let expected = key.algorithm().signature_len();
    if signature.len() != expected {
        return Err(SignatureLengthError {
            algorithm: key.algorithm(),
            expected,
            actual: signature.len(),
        }
        .into());
    }
    if !key.verify(&to_be_signed(protected_bytes, payload)?, signature) {
        return Err(CoseError::Signature);
    }

    Ok(VerifiedSign1 {
        payload: payload.to_vec(),
        kid: protected.kid.map(<[u8]>::to_vec),
        typ: protected.typ.map(ContentType::from),
        content_type: protected.content_type.map(ContentType::from),
        cwt_claims: protected.cwt_claims.unwrap_or_default(),
    })
}

/// Reads the `kid` (label 4) of a `COSE_Sign1` message's **protected** header, **without
/// verifying anything**: no signature is checked and no key is involved, so the result
/// is a hint for finding the key and proves nothing.
///
/// The message is read by the code [`verify_sign1`] reads it with, and held to every rule of
/// it that needs no key: the structure, the rules of each header map (a label twice, `crit`,
/// the types of the parameters read), no label in both maps, `typ` and the CWT Claims
/// parameter not in the unprotected header, and an `alg` in the protected header. What needs
/// the key (that `alg` is the key's, and the signature) is not checked, so a message whose
/// `alg` is not the key's still gives its `kid`. A `kid` in the unprotected header is not
/// returned, as [`verify_sign1`] does not
/// return one: nothing authenticates it, and a verified message never reports it.
///
/// `Ok(None)` when the protected header has no `kid`.
///
/// # Errors
/// [`CoseError`], naming the first rule the message breaks.
pub fn unverified_protected_kid(message: &[u8]) -> Result<Option<Vec<u8>>, CoseError> {
    let parts = read_parts(message)?;
    Ok(parts.protected.kid.map(<[u8]>::to_vec))
}

/// What verifying a `COSE_Sign1` needs of it, its protected header read.
struct Sign1Parts<'a> {
    protected_bytes: &'a [u8],
    protected: Bucket<'a>,
    payload: &'a [u8],
    signature: &'a [u8],
}

/// Reads the message and applies every rule that needs no key: the structure, each
/// header map, and what the two maps must satisfy together.
fn read_parts(message: &[u8]) -> Result<Sign1Parts<'_>, CoseError> {
    let mut reader: Reader<'_> = SliceReader::new(message);

    if cbor::next_is_tag(&mut reader)? && cbor::read_tag(&mut reader)? != SIGN1_TAG {
        return Err(CoseError::WrongTag);
    }
    if cbor::read_array_len(&mut reader, "the COSE_Sign1 array")? != 4 {
        return Err(CoseError::ArrayLength);
    }
    let protected_bytes = cbor::read_bytes(&mut reader, "the protected header")?;
    let unprotected = header::read_bucket(&mut reader)?;
    if cbor::next_is_null(&mut reader)? {
        return Err(CoseError::DetachedPayload);
    }
    let payload = cbor::read_bytes(&mut reader, "the payload")?;
    let signature = cbor::read_bytes(&mut reader, "the signature")?;
    if !cbor::finished(&mut reader) {
        return Err(CoseError::TrailingBytes);
    }

    let protected = read_protected(protected_bytes)?;
    check_buckets(&protected, &unprotected)?;
    Ok(Sign1Parts {
        protected_bytes,
        protected,
        payload,
        signature,
    })
}

/// The protected header map held in the byte string. A zero-length byte string is the
/// empty header (RFC 9052 §3, which also has a recipient accept the empty map).
fn read_protected(bytes: &[u8]) -> Result<Bucket<'_>, CoseError> {
    if bytes.is_empty() {
        return Ok(Bucket::default());
    }
    let mut reader = SliceReader::new(bytes);
    let bucket = header::read_bucket(&mut reader)?;
    if cbor::finished(&mut reader) {
        Ok(bucket)
    } else {
        Err(CoseError::Malformed("bytes after the protected header map"))
    }
}

/// The rules that need both buckets and no key, the last of them that `alg` is in the
/// protected header.
fn check_buckets(protected: &Bucket<'_>, unprotected: &Bucket<'_>) -> Result<(), CoseError> {
    if unprotected.typ.is_some() {
        return Err(CoseError::TypeNotProtected);
    }
    if unprotected.cwt_claims.is_some() {
        return Err(CoseError::CwtClaimsNotProtected);
    }
    if protected
        .labels
        .intersection(&unprotected.labels)
        .next()
        .is_some()
    {
        return Err(CoseError::LabelInBothBuckets);
    }
    if protected.alg.is_none() {
        return Err(if unprotected.alg.is_some() {
            CoseError::AlgorithmNotProtected
        } else {
            CoseError::MissingAlgorithm
        });
    }
    Ok(())
}

/// The rule that needs the key: the protected `alg`, which [`check_buckets`] has found, is
/// the key's.
fn check_algorithm(protected: &Bucket<'_>, key: &PublicKey) -> Result<(), CoseError> {
    match protected.alg {
        Some(Alg::Integer(alg)) if accepts_cose_alg(key.algorithm(), alg) => Ok(()),
        _ => Err(CoseError::AlgorithmMismatch),
    }
}
