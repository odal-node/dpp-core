//! DER as a list of elements, each with its bytes as they stand.
//!
//! What is signed has to be hashed as it was sent, so it is cut out and not written again.

use der::asn1::ObjectIdentifier;
use der::{AnyRef, Decode, Reader, SliceReader, Tag, TagNumber, Tagged};

use super::error::X509Error;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Element<'a> {
    pub(crate) tag: Tag,
    /// The contents, without tag and length.
    pub(crate) value: &'a [u8],
    /// Tag, length and contents.
    pub(crate) raw: &'a [u8],
}

pub(crate) fn malformed(what: &str) -> X509Error {
    X509Error::Malformed(what.to_owned())
}

/// Every element in `bytes`, which holds nothing else.
pub(crate) fn elements(bytes: &[u8]) -> Result<Vec<Element<'_>>, X509Error> {
    let mut reader = SliceReader::new(bytes)?;
    let mut found = Vec::new();
    while !reader.is_finished() {
        let start = usize::try_from(reader.position())?;
        let any = AnyRef::decode(&mut reader)?;
        let end = usize::try_from(reader.position())?;
        found.push(Element {
            tag: any.tag(),
            value: any.value(),
            raw: &bytes[start..end],
        });
    }
    Ok(found)
}

/// The one element that makes up all of `bytes`.
pub(crate) fn only<'a>(bytes: &'a [u8], what: &str) -> Result<Element<'a>, X509Error> {
    match elements(bytes)?[..] {
        [element] => Ok(element),
        _ => Err(malformed(what)),
    }
}

/// `[number]`, constructed.
pub(crate) fn context(number: u32) -> Tag {
    Tag::ContextSpecific {
        constructed: true,
        number: TagNumber(number),
    }
}

impl<'a> Element<'a> {
    /// The elements inside, if this has `tag`.
    pub(crate) fn inside(&self, tag: Tag, what: &str) -> Result<Vec<Element<'a>>, X509Error> {
        if self.tag != tag {
            return Err(malformed(what));
        }
        elements(self.value)
    }

    pub(crate) fn octets(&self, what: &str) -> Result<&'a [u8], X509Error> {
        if self.tag != Tag::OctetString {
            return Err(malformed(what));
        }
        Ok(self.value)
    }

    pub(crate) fn read<T: Decode<'a>>(&self) -> Result<T, X509Error>
    where
        X509Error: From<T::Error>,
    {
        Ok(T::from_der(self.raw)?)
    }

    /// The identifier in an `AlgorithmIdentifier`.
    pub(crate) fn algorithm(&self) -> Result<ObjectIdentifier, X509Error> {
        const WHAT: &str = "an algorithm in it cannot be read";
        let parts = self.inside(Tag::Sequence, WHAT)?;
        parts.first().ok_or_else(|| malformed(WHAT))?.read()
    }

    /// The octets of a `BIT STRING` that has no loose bits.
    pub(crate) fn whole_bits(&self, what: &str) -> Result<&'a [u8], X509Error> {
        match (self.tag, self.value) {
            (Tag::BitString, [0, octets @ ..]) => Ok(octets),
            _ => Err(malformed(what)),
        }
    }
}

/// Refuse a list of extensions with one that is critical. Nothing that calls this knows any.
pub(crate) fn refuse_critical(extensions: &[Element<'_>]) -> Result<(), X509Error> {
    const WHAT: &str = "an extension in it cannot be read";
    for extension in extensions {
        match extension.inside(Tag::Sequence, WHAT)?[..] {
            [_id, _value] => {}
            [id, critical, _value] => {
                if critical.read::<bool>()? {
                    let id: ObjectIdentifier = id.read()?;
                    let what = format!("the critical extension {id}");
                    return Err(X509Error::Unsupported(what));
                }
            }
            _ => return Err(malformed(WHAT)),
        }
    }
    Ok(())
}
