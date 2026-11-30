//! A cheap shape check for the token a time-stamping port returns.

/// DER of the `id-signedData` object identifier, 1.2.840.113549.1.7.2, with its tag and
/// length: the content type of every RFC 3161 `TimeStampToken`.
const SIGNED_DATA_OID: [u8; 11] = [
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02,
];

/// Whether `token` has the outer shape of an RFC 3161 `TimeStampToken`: a CMS
/// `ContentInfo` — a `SEQUENCE` that opens with the `id-signedData` content type.
///
/// This is not parsing and not validation. It exists to refuse the mistakes that
/// otherwise travel quietly into a signature and fail only in a validator, years later:
///
/// - the whole `TimeStampResp` where the `TimeStampToken` inside it was meant. Both are
///   DER `SEQUENCE`s, but a response opens with its `PKIStatusInfo`, not with a content
///   type;
/// - base64 or PEM text, an HTTP body, or an empty or truncated buffer;
/// - a `SEQUENCE` with trailing bytes after it.
///
/// A definite length must account for every remaining byte. BER's indefinite length
/// (`0x80`), which some time-stamping services still emit, is accepted without being
/// walked. Whether the token's message imprint matches what was sent, whether its signature
/// verifies and whether its certificate is trusted remain the port's to establish.
#[must_use]
pub(crate) fn is_time_stamp_token(token: &[u8]) -> bool {
    let Some((&0x30, rest)) = token.split_first() else {
        return false;
    };
    let Some((&length, rest)) = rest.split_first() else {
        return false;
    };
    let body = match length {
        0x80 => rest,
        short if short < 0x80 => {
            if usize::from(short) != rest.len() {
                return false;
            }
            rest
        }
        long => {
            let count = usize::from(long & 0x7f);
            if count > std::mem::size_of::<u32>() || rest.len() < count {
                return false;
            }
            let (length_octets, body) = rest.split_at(count);
            let declared = length_octets
                .iter()
                .fold(0usize, |total, octet| (total << 8) | usize::from(*octet));
            if declared != body.len() {
                return false;
            }
            body
        }
    };
    body.starts_with(&SIGNED_DATA_OID)
}
