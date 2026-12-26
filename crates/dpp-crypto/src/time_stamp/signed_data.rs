//! The CMS `SignedData` a token is wrapped in (RFC 5652), as far as a token uses it.

use der::Tag;
use der::asn1::ObjectIdentifier;
use sha1::Sha1;
use sha2::Digest;

use super::error::{TimeStampTokenError, malformed};
use crate::x509::algorithm::{Hash, SHA_1, SHA_256};
use crate::x509::der_elements::{Element, context, only};

const SIGNED_DATA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.7.2");
/// `id-ct-TSTInfo`, the content type of a time-stamp token.
const TST_INFO: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.1.4");

const CONTENT_TYPE: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.3");
const MESSAGE_DIGEST: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.4");
/// `id-aa-signingCertificate` (RFC 2634 §5.4).
const SIGNING_CERTIFICATE: ObjectIdentifier =
    ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.2.12");
/// `id-aa-signingCertificateV2` (RFC 5035 §3).
const SIGNING_CERTIFICATE_V2: ObjectIdentifier =
    ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.2.47");

pub(super) struct SignedData<'a> {
    /// The DER of the `TSTInfo`.
    pub(super) content: &'a [u8],
    /// Every element of the certificate set. One can be something else than a certificate.
    pub(super) certificates: Vec<Element<'a>>,
    pub(super) signer: SignerInfo<'a>,
}

pub(super) struct SignerInfo<'a> {
    /// Which certificate signed: its issuer and serial number, or its key identifier.
    pub(super) names: Element<'a>,
    pub(super) digest_algorithm: ObjectIdentifier,
    /// An `AlgorithmIdentifier`.
    pub(super) signature_algorithm: Element<'a>,
    pub(super) signature: &'a [u8],
    attributes: Element<'a>,
}

/// The certificate a signer says that it signed with, once for each attribute it says so in.
///
/// There are two attributes for it, and RFC 5816 §2.2.1 allows either: the older one, with SHA-1,
/// and the one for other hashes. Some services send both, and then both have to name it.
pub(super) struct NamedSigner<'a>(Vec<NamedCertificate<'a>>);

impl NamedSigner<'_> {
    /// Whether it is `certificate`. It is none if the signer names none.
    pub(super) fn is(&self, certificate: &[u8]) -> Result<bool, TimeStampTokenError> {
        for named in &self.0 {
            if !named.is_of(certificate)? {
                return Ok(false);
            }
        }
        Ok(!self.0.is_empty())
    }
}

/// An `ESSCertID` (RFC 2634 §5.4.1) or an `ESSCertIDv2` (RFC 5035 §4).
struct NamedCertificate<'a> {
    algorithm: ObjectIdentifier,
    hash: &'a [u8],
}

impl NamedCertificate<'_> {
    /// SHA-1 is enough to say which certificate it is. To put another one in its place, somebody
    /// would need a second certificate for the same key, with the same hash.
    fn is_of(&self, certificate: &[u8]) -> Result<bool, TimeStampTokenError> {
        let hash = match self.algorithm {
            SHA_1 => Sha1::digest(certificate).to_vec(),
            other => Hash::named(other)?.of(certificate),
        };
        Ok(hash == self.hash)
    }
}

impl<'a> SignedData<'a> {
    pub(super) fn read(token: &'a [u8]) -> Result<Self, TimeStampTokenError> {
        const OUTER: &str = "it is not a CMS ContentInfo with signed data";
        const ONE_SIGNER: &str = "it does not have exactly one signer";

        let outer = only(token, OUTER)?.inside(Tag::Sequence, OUTER)?;
        let [kind, content] = outer[..] else {
            return Err(malformed(OUTER));
        };
        if kind.read::<ObjectIdentifier>()? != SIGNED_DATA || content.tag != context(0) {
            return Err(malformed(OUTER));
        }
        let signed = only(content.value, OUTER)?.inside(Tag::Sequence, OUTER)?;

        // version, digestAlgorithms, encapContentInfo, [0] certificates, [1] crls, signerInfos
        let [_, _, encapsulated, optional @ .., signers] = &signed[..] else {
            return Err(malformed("its signed data is not complete"));
        };
        let certificates = optional.iter().find(|element| element.tag == context(0));
        let certificates = certificates.map_or(Ok(Vec::new()), |set| {
            set.inside(context(0), "its certificates cannot be read")
        })?;
        let [signer] = signers.inside(Tag::Set, ONE_SIGNER)?[..] else {
            return Err(malformed(ONE_SIGNER));
        };
        Ok(Self {
            content: content_of(encapsulated)?,
            certificates,
            signer: SignerInfo::read(&signer)?,
        })
    }
}

fn content_of<'a>(encapsulated: &Element<'a>) -> Result<&'a [u8], TimeStampTokenError> {
    const WHAT: &str = "its content is not a time-stamp";
    match encapsulated.inside(Tag::Sequence, WHAT)?[..] {
        [kind, content]
            if kind.read::<ObjectIdentifier>()? == TST_INFO && content.tag == context(0) =>
        {
            Ok(only(content.value, WHAT)?.octets(WHAT)?)
        }
        _ => Err(malformed(WHAT)),
    }
}

impl<'a> SignerInfo<'a> {
    fn read(signer: &Element<'a>) -> Result<Self, TimeStampTokenError> {
        const WHAT: &str = "its signer information is not complete";
        // version, sid, digestAlgorithm, [0] signedAttrs, signatureAlgorithm, signature, and
        // perhaps [1] unsignedAttrs, which nobody signed and nothing here reads. Signed
        // attributes may be absent in CMS, and may not when the content is a time-stamp.
        let [_, names, digest, attributes, algorithm, signature, ..] =
            signer.inside(Tag::Sequence, WHAT)?[..]
        else {
            return Err(malformed(WHAT));
        };
        if attributes.tag != context(0) {
            return Err(malformed("it has no signed attributes"));
        }
        // The signature is over their DER (RFC 5652 §5.3 and §5.4), which has one order for a
        // `SET OF`. In another one, readers that bring them in order would see other bytes signed.
        let in_it = attributes.inside(context(0), WHAT)?;
        if !in_it.is_sorted_by_key(|attribute| attribute.raw) {
            return Err(malformed(
                "its signed attributes are not in the order of DER",
            ));
        }
        Ok(Self {
            names,
            digest_algorithm: digest.algorithm()?,
            signature_algorithm: algorithm,
            signature: signature.octets(WHAT)?,
            attributes,
        })
    }

    /// The bytes the signature is over: the attributes under the tag of a `SET`, and not under
    /// the `[0]` they are sent with (RFC 5652 §5.4).
    pub(super) fn signed_bytes(&self) -> Vec<u8> {
        let mut bytes = self.attributes.raw.to_vec();
        bytes[0] = 0x31;
        bytes
    }

    /// Whether the signed attributes say that the content is a `TSTInfo` with this `digest`. RFC
    /// 5652 §5.3 wants both in them, and one that is missing does not say that anything changed.
    pub(super) fn covers(&self, digest: &[u8]) -> Result<bool, TimeStampTokenError> {
        let kind = self.attribute(CONTENT_TYPE)?;
        let stated = self.attribute(MESSAGE_DIGEST)?;
        let (Some(kind), Some(stated)) = (kind, stated) else {
            return Err(malformed("its signed attributes do not say what is signed"));
        };
        Ok(kind.read::<ObjectIdentifier>()? == TST_INFO
            && stated.octets("its message digest cannot be read")? == digest)
    }

    pub(super) fn named_signer(&self) -> Result<NamedSigner<'a>, TimeStampTokenError> {
        let mut named = Vec::new();
        for (attribute, hash) in [
            (SIGNING_CERTIFICATE, SHA_1),
            (SIGNING_CERTIFICATE_V2, SHA_256),
        ] {
            if let Some(attribute) = self.attribute(attribute)? {
                named.push(Self::certificate_in(&attribute, hash)?);
            }
        }
        Ok(NamedSigner(named))
    }

    /// The certificate that `attribute` names, by a hash with `algorithm` where it names none.
    fn certificate_in(
        attribute: &Element<'a>,
        algorithm: ObjectIdentifier,
    ) -> Result<NamedCertificate<'a>, TimeStampTokenError> {
        const WHAT: &str = "the certificate it names cannot be read";
        let first = |element: &Element<'a>| {
            let inside = element.inside(Tag::Sequence, WHAT)?;
            inside.first().copied().ok_or_else(|| malformed(WHAT))
        };
        // The first certificate named is the one that signed; more are its issuers.
        let certificate = first(&first(attribute)?)?.inside(Tag::Sequence, WHAT)?;
        match certificate[..] {
            [hash, ..] if hash.tag == Tag::OctetString => Ok(NamedCertificate {
                algorithm,
                hash: hash.value,
            }),
            [algorithm, hash, ..] => Ok(NamedCertificate {
                algorithm: algorithm.algorithm()?,
                hash: hash.octets(WHAT)?,
            }),
            _ => Err(malformed(WHAT)),
        }
    }

    /// The one value of the one attribute with `id`. Two of a kind are refused, since readers
    /// could each take another one.
    fn attribute(&self, id: ObjectIdentifier) -> Result<Option<Element<'a>>, TimeStampTokenError> {
        const WHAT: &str = "its signed attributes cannot be read";
        let mut found = None;
        for attribute in self.attributes.inside(context(0), WHAT)? {
            let [kind, values] = attribute.inside(Tag::Sequence, WHAT)?[..] else {
                return Err(malformed(WHAT));
            };
            if kind.read::<ObjectIdentifier>()? != id {
                continue;
            }
            let [value] = values.inside(Tag::Set, WHAT)?[..] else {
                return Err(malformed(WHAT));
            };
            if found.replace(value).is_some() {
                return Err(malformed("a signed attribute is there twice"));
            }
        }
        Ok(found)
    }
}
