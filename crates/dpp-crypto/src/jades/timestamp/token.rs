//! A cheap shape check for the token a time-stamping port returns.

/// DER of the `id-signedData` object identifier, 1.2.840.113549.1.7.2, with its tag and
/// length: the content type of every RFC 3161 `TimeStampToken`.
const SIGNED_DATA_OID: [u8; 11] = [
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02,
];

const SEQUENCE: u8 = 0x30;
/// `[0] EXPLICIT`, the tag of a `ContentInfo`'s `content`.
const CONTENT: u8 = 0xa0;

/// How a BER length is written: the number of content octets, or a marker that the
/// contents run to an end-of-contents pair of zero octets.
enum Length {
    Definite(usize),
    Indefinite,
}

fn split_length(bytes: &[u8]) -> Option<(Length, &[u8])> {
    let (&first, rest) = bytes.split_first()?;
    match first {
        0x80 => Some((Length::Indefinite, rest)),
        short if short < 0x80 => Some((Length::Definite(usize::from(short)), rest)),
        long => {
            let count = usize::from(long & 0x7f);
            if count > std::mem::size_of::<u32>() || rest.len() < count {
                return None;
            }
            let (octets, rest) = rest.split_at(count);
            let declared = octets
                .iter()
                .fold(0usize, |total, octet| (total << 8) | usize::from(*octet));
            Some((Length::Definite(declared), rest))
        }
    }
}

/// The content octets of the one element with `tag` that makes up all of `bytes`. A
/// definite length must account for every remaining byte; an indefinite one must end in its
/// end-of-contents pair, and what lies between is not walked.
fn contents(bytes: &[u8], tag: u8) -> Option<&[u8]> {
    let (&found, rest) = bytes.split_first()?;
    if found != tag {
        return None;
    }
    match split_length(rest)? {
        (Length::Definite(declared), body) => (declared == body.len()).then_some(body),
        (Length::Indefinite, body) => body.strip_suffix(&[0x00, 0x00]),
    }
}

/// Whether `token` has the outer shape of an RFC 3161 `TimeStampToken`: a CMS
/// `ContentInfo` — a `SEQUENCE` of the `id-signedData` content type and, in `[0]`, the
/// `SignedData` `SEQUENCE` that a time-stamp token always has.
///
/// This is not parsing and not validation. It exists to refuse the mistakes that
/// otherwise travel quietly into a signature and fail only in a validator, years later:
///
/// - the whole `TimeStampResp` where the `TimeStampToken` inside it was meant. Both are
///   DER `SEQUENCE`s, but a response opens with its `PKIStatusInfo`, not with a content
///   type;
/// - base64 or PEM text, an HTTP body, or an empty or truncated buffer, including one that
///   stops after the content type;
/// - a `SEQUENCE` with trailing bytes after it.
///
/// A definite length must account for every remaining byte. BER's indefinite length
/// (`0x80`), which some time-stamping services still emit, is accepted when its
/// end-of-contents octets are there, without walking what they enclose. Whether the
/// `SignedData` is well formed, whether the token's message imprint matches what was sent,
/// whether its signature verifies and whether its certificate is trusted remain the port's
/// to establish.
#[must_use]
pub(crate) fn is_time_stamp_token(token: &[u8]) -> bool {
    contents(token, SEQUENCE)
        .and_then(|content_info| content_info.strip_prefix(&SIGNED_DATA_OID))
        .and_then(|after_type| contents(after_type, CONTENT))
        .is_some_and(|signed_data| signed_data.first() == Some(&SEQUENCE))
}
