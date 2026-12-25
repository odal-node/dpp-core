//! The parts of a `CertificateList` (RFC 5280 §5.1).
//!
//! RFC 5280 §5 asks for lists of version 1 to be read as well as those of version 2. They leave
//! the version out, and the type of the `x509-cert` crate wants one.

use der::Tag;
use x509_cert::crl::RevokedCert;
use x509_cert::ext::Extension;
use x509_cert::name::Name;
use x509_cert::time::Time;

use crate::x509::X509Error;
use crate::x509::der_elements::{Element, context, malformed, only};

pub(super) struct CertificateList<'a> {
    /// The part the issuer signed, the `AlgorithmIdentifier` of the signature, and the signature.
    pub(super) signed: &'a [u8],
    pub(super) algorithm: Element<'a>,
    pub(super) signature: &'a [u8],
    pub(super) issuer: Name,
    pub(super) this_update: Time,
    pub(super) next_update: Option<Time>,
    pub(super) entries: Vec<RevokedCert>,
    pub(super) extensions: Vec<Extension>,
}

impl<'a> CertificateList<'a> {
    pub(super) fn read(raw: &'a [u8]) -> Result<Self, X509Error> {
        const WHAT: &str = "it is not a revocation list";
        let [signed, algorithm, signature] = only(raw, WHAT)?.inside(Tag::Sequence, WHAT)?[..]
        else {
            return Err(malformed(WHAT));
        };
        let mut members = signed.inside(Tag::Sequence, WHAT)?.into_iter().peekable();
        let version = members.next_if(|member| member.tag == Tag::Integer);
        let has_version = version.is_some();
        if version
            .map(|version| version.read::<u8>())
            .transpose()?
            .is_some_and(|it| it != 1)
        {
            return Err(X509Error::Unsupported(
                "another version of a list".to_owned(),
            ));
        }
        let mut next = || members.next().ok_or_else(|| malformed(WHAT));
        let (own_algorithm, issuer, this_update) = (next()?, next()?, next()?);
        // RFC 5280 §5.1.1.2.
        if own_algorithm.raw != algorithm.raw {
            return Err(malformed("it names two signature algorithms"));
        }
        let next_update = members
            .next_if(|member| matches!(member.tag, Tag::UtcTime | Tag::GeneralizedTime))
            .map(|time| time.read())
            .transpose()?;
        let entries: Option<Vec<RevokedCert>> = members
            .next_if(|member| member.tag == Tag::Sequence)
            .map(|entries| entries.read())
            .transpose()?;
        let extensions: Option<Vec<Extension>> = members
            .next_if(|member| member.tag == context(0))
            .map(|extensions| only(extensions.value, WHAT)?.read())
            .transpose()?;
        if members.next().is_some() {
            return Err(malformed(WHAT));
        }
        let entries = entries.unwrap_or_default();
        let mut of_entries = entries.iter();
        let is_extended =
            extensions.is_some() || of_entries.any(|entry| entry.crl_entry_extensions.is_some());
        if is_extended && !has_version {
            return Err(malformed("it has extensions and is of version 1"));
        }
        Ok(Self {
            signed: signed.raw,
            algorithm,
            signature: signature.whole_bits(WHAT)?,
            issuer: issuer.read()?,
            this_update: this_update.read()?,
            next_update,
            entries,
            extensions: extensions.unwrap_or_default(),
        })
    }
}
