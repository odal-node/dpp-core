//! The hashes and signatures that are supported in certificates and time-stamp tokens.

use der::asn1::ObjectIdentifier;
use der::{Decode, Tag};
use p256::ecdsa::signature::hazmat::PrehashVerifier;
use rsa::pkcs1::DecodeRsaPublicKey;
use rsa::{Pkcs1v15Sign, Pss};
use sha2::{Digest, Sha256, Sha384, Sha512};
use x509_cert::spki::SubjectPublicKeyInfoOwned;

use super::der_elements::{Element, context, malformed, only};
use super::error::X509Error;

const fn oid(text: &str) -> ObjectIdentifier {
    ObjectIdentifier::new_unwrap(text)
}

/// For naming a certificate only. No signature with it is supported.
pub(crate) const SHA_1: ObjectIdentifier = oid("1.3.14.3.2.26");
pub(crate) const SHA_256: ObjectIdentifier = oid("2.16.840.1.101.3.4.2.1");
const SHA_384: ObjectIdentifier = oid("2.16.840.1.101.3.4.2.2");
const SHA_512: ObjectIdentifier = oid("2.16.840.1.101.3.4.2.3");

const RSA: ObjectIdentifier = oid("1.2.840.113549.1.1.1");
const RSA_SHA_256: ObjectIdentifier = oid("1.2.840.113549.1.1.11");
const RSA_SHA_384: ObjectIdentifier = oid("1.2.840.113549.1.1.12");
const RSA_SHA_512: ObjectIdentifier = oid("1.2.840.113549.1.1.13");
const RSA_PSS: ObjectIdentifier = oid("1.2.840.113549.1.1.10");
const MGF_1: ObjectIdentifier = oid("1.2.840.113549.1.1.8");
const ECDSA_SHA_256: ObjectIdentifier = oid("1.2.840.10045.4.3.2");
const ECDSA_SHA_384: ObjectIdentifier = oid("1.2.840.10045.4.3.3");
const ECDSA_SHA_512: ObjectIdentifier = oid("1.2.840.10045.4.3.4");

const EC_KEY: ObjectIdentifier = oid("1.2.840.10045.2.1");
const P_256: ObjectIdentifier = oid("1.2.840.10045.3.1.7");
const P_384: ObjectIdentifier = oid("1.3.132.0.34");
const P_521: ObjectIdentifier = oid("1.3.132.0.35");

/// The first octet of an elliptic curve key with both coordinates (RFC 5480 §2.2).
const UNCOMPRESSED: u8 = 4;

/// In bits. Almost half of the services in the EU trusted lists had a key of this length in December
/// 2026. By ETSI TS 119 312 V2.1.1, clause 8.4, no certificate for a key under 3,000 bits is issued
/// after 2026-12-31, and the last ones end in 2028.
const SHORTEST_RSA_KEY: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hash {
    Sha256,
    Sha384,
    Sha512,
}

impl Hash {
    pub(crate) fn named(id: ObjectIdentifier) -> Result<Self, X509Error> {
        match id {
            SHA_256 => Ok(Self::Sha256),
            SHA_384 => Ok(Self::Sha384),
            SHA_512 => Ok(Self::Sha512),
            _ => Err(unsupported("the hash", id)),
        }
    }

    pub(crate) fn of(self, bytes: &[u8]) -> Vec<u8> {
        match self {
            Self::Sha256 => Sha256::digest(bytes).to_vec(),
            Self::Sha384 => Sha384::digest(bytes).to_vec(),
            Self::Sha512 => Sha512::digest(bytes).to_vec(),
        }
    }

    fn pkcs1v15(self) -> Pkcs1v15Sign {
        match self {
            Self::Sha256 => Pkcs1v15Sign::new::<Sha256>(),
            Self::Sha384 => Pkcs1v15Sign::new::<Sha384>(),
            Self::Sha512 => Pkcs1v15Sign::new::<Sha512>(),
        }
    }
}

fn unsupported(what: &str, id: ObjectIdentifier) -> X509Error {
    X509Error::Unsupported(format!("{what} {id}"))
}

/// How a signature is made. The family and the hash are in one, so that neither is taken from
/// anywhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scheme {
    /// PKCS #1 v1.5.
    Rsa(Hash),
    RsaPss {
        hash: Hash,
        /// In octets.
        salt: usize,
    },
    Ecdsa(Hash),
}

impl Scheme {
    /// Read an `AlgorithmIdentifier`. `content` is the hash of the content, for `rsaEncryption`.
    pub(super) fn read(algorithm: &Element<'_>, content: Option<Hash>) -> Result<Self, X509Error> {
        match (algorithm.algorithm()?, content) {
            (RSA, Some(content)) => Ok(Self::Rsa(content)),
            (RSA_SHA_256, _) => Ok(Self::Rsa(Hash::Sha256)),
            (RSA_SHA_384, _) => Ok(Self::Rsa(Hash::Sha384)),
            (RSA_SHA_512, _) => Ok(Self::Rsa(Hash::Sha512)),
            (RSA_PSS, _) => Self::read_pss(algorithm),
            (ECDSA_SHA_256, _) => Ok(Self::Ecdsa(Hash::Sha256)),
            (ECDSA_SHA_384, _) => Ok(Self::Ecdsa(Hash::Sha384)),
            (ECDSA_SHA_512, _) => Ok(Self::Ecdsa(Hash::Sha512)),
            (other, _) => Err(unsupported("the signature algorithm", other)),
        }
    }

    /// `RSASSA-PSS-params` (RFC 4055 §3.1). A hash that is left out is SHA-1, which is not
    /// supported. The hash for the mask is to be the same one, as the RFC recommends.
    fn read_pss(algorithm: &Element<'_>) -> Result<Self, X509Error> {
        const WHAT: &str = "the parameters of RSASSA-PSS cannot be read";
        let [_, parameters] = algorithm.inside(Tag::Sequence, WHAT)?[..] else {
            return Err(malformed(WHAT));
        };
        let members = parameters.inside(Tag::Sequence, WHAT)?;
        if !members.is_sorted_by(|one, next| one.tag < next.tag) {
            return Err(malformed(WHAT));
        }
        let (mut hash, mut mask, mut salt) = (None, None, 20);
        for member in members {
            let value = only(member.value, WHAT)?;
            if member.tag == context(0) {
                hash = Some(Hash::named(value.algorithm()?)?);
            } else if member.tag == context(1) {
                let [function, of] = value.inside(Tag::Sequence, WHAT)?[..] else {
                    return Err(malformed(WHAT));
                };
                let function = function.read()?;
                if function != MGF_1 {
                    return Err(unsupported("the mask function", function));
                }
                mask = Some(Hash::named(of.algorithm()?)?);
            } else if member.tag == context(2) {
                salt = value.read::<u16>()?.into();
            } else if member.tag != context(3) || value.read::<u8>()? != 1 {
                return Err(malformed(WHAT));
            }
        }
        match (hash, mask) {
            (Some(hash), Some(mask)) if hash == mask => Ok(Self::RsaPss { hash, salt }),
            _ => Err(X509Error::Unsupported(
                "RSASSA-PSS with SHA-1 or with two hashes".to_owned(),
            )),
        }
    }

    const fn hash(self) -> Hash {
        match self {
            Self::Rsa(hash) | Self::RsaPss { hash, .. } | Self::Ecdsa(hash) => hash,
        }
    }
}

/// Whether an ECDSA signature in DER is good, with the types of the crate for the curve.
macro_rules! is_signed_on {
    ($curve:ident, $public:expr, $digest:expr, $signature:expr) => {{
        let key = $curve::ecdsa::VerifyingKey::from_sec1_bytes($public);
        let signature = $curve::ecdsa::Signature::from_der($signature);
        key.is_ok_and(|key| {
            signature.is_ok_and(|signature| key.verify_prehash($digest, &signature).is_ok())
        })
    }};
}

/// Verify `signature` over `bytes` with the key in a certificate.
///
/// `algorithm` is the `AlgorithmIdentifier` of the signature. `content` is the hash the signer
/// used for the content, where a signature names one apart. The two have to be the same (RFC 8933
/// §3), and plain `rsaEncryption`, which names no hash, takes that one (RFC 3370 §3.2).
pub(crate) fn verify(
    key: &SubjectPublicKeyInfoOwned,
    algorithm: &Element<'_>,
    content: Option<ObjectIdentifier>,
    bytes: &[u8],
    signature: &[u8],
) -> Result<(), X509Error> {
    let content = content.map(Hash::named).transpose()?;
    let scheme = Scheme::read(algorithm, content)?;
    let hash = scheme.hash();
    if content.is_some_and(|content| content != hash) {
        return Err(malformed("its content and its signature have two hashes"));
    }
    let digest = hash.of(bytes);
    let public = key.subject_public_key.raw_bytes();
    let curve = key.algorithm.parameters.as_ref();
    let curve = curve.and_then(|curve| curve.decode_as::<ObjectIdentifier>().ok());
    // The compressed form need not be supported. With both, one key has two hashes, and an OCSP
    // response names an issuer by the hash of its key: a revocation would count for one of them.
    if key.algorithm.oid == EC_KEY && public.first() != Some(&UNCOMPRESSED) {
        let what = "an elliptic curve key that is not uncompressed";
        return Err(X509Error::Unsupported(what.to_owned()));
    }
    let is_good = match (scheme, key.algorithm.oid, curve) {
        (Scheme::Rsa(_), RSA, _) => {
            let checked = rsa_key(public)?.verify(hash.pkcs1v15(), &digest, signature);
            checked.is_ok()
        }
        (Scheme::RsaPss { salt, .. }, RSA, _) => {
            let key = rsa_key(public)?;
            let checked = match hash {
                Hash::Sha256 => key.verify(Pss::<Sha256>::new_with_salt(salt), &digest, signature),
                Hash::Sha384 => key.verify(Pss::<Sha384>::new_with_salt(salt), &digest, signature),
                Hash::Sha512 => key.verify(Pss::<Sha512>::new_with_salt(salt), &digest, signature),
            };
            checked.is_ok()
        }
        (Scheme::Ecdsa(_), EC_KEY, Some(P_256)) => is_signed_on!(p256, public, &digest, signature),
        (Scheme::Ecdsa(_), EC_KEY, Some(P_384)) => is_signed_on!(p384, public, &digest, signature),
        (Scheme::Ecdsa(_), EC_KEY, Some(P_521)) => is_signed_on!(p521, public, &digest, signature),
        (Scheme::Ecdsa(_), EC_KEY, Some(other)) => return Err(unsupported("the curve", other)),
        _ => return Err(unsupported("the key", key.algorithm.oid)),
    };
    if is_good {
        Ok(())
    } else {
        Err(X509Error::BrokenSignature)
    }
}

/// The length is looked at first, because the `rsa` crate counts it in whole octets, and refuses a
/// very short key without saying why.
fn rsa_key(public: &[u8]) -> Result<rsa::PublicKey, X509Error> {
    let modulus = rsa::pkcs1::RsaPublicKeyRef::from_der(public)?.modulus;
    let modulus = modulus.as_bytes();
    let unused = modulus.first().map_or(0, |first| first.leading_zeros());
    if modulus.len() * 8 < SHORTEST_RSA_KEY + unused as usize {
        return Err(X509Error::WeakKey);
    }
    rsa::PublicKey::from_pkcs1_der(public)
        .map_err(|_| X509Error::Unsupported("an RSA key of this length or exponent".to_owned()))
}
