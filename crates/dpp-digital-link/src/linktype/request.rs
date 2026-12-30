//! Resolution request and HTTP `Accept`-header media-type negotiation.

use dpp_domain::DisclosureSet;

use super::media_type::DppMediaType;
use super::vocabulary::Gs1LinkType;

/// A parsed resolution request combining the Digital Link with negotiation hints.
#[derive(Debug, Clone)]
pub struct ResolutionRequest {
    /// The requested link type (from `?linkType=` query parameter).
    pub link_type: Option<Gs1LinkType>,
    /// The requested media type (from `Accept` header).
    pub media_type: Option<DppMediaType>,
    /// The classes the caller may see, which follow from their credential.
    /// [`DisclosureSet::PUBLIC`] without one.
    pub classes: DisclosureSet,
}

impl ResolutionRequest {
    /// Build a resolution request from an HTTP `Accept` header string.
    ///
    /// Parses q-values per RFC 9110 §12.4 and selects the highest-priority
    /// non-wildcard media type. Wildcards (`*/*`, `application/*`) are
    /// deprioritised below explicit types at the same q-value. The `q` may follow
    /// other parameters and be written in either case. One that is not a number
    /// from 0 to 1 is read as if it were not there.
    pub fn from_accept_header(accept: &str) -> Self {
        Self {
            link_type: None,
            media_type: parse_best_media_type(accept),
            classes: DisclosureSet::PUBLIC,
        }
    }
}

/// The parts of `text` between the separators that stand outside quotes. A parameter's value
/// may be a quoted string (RFC 9110 §5.6.4), in which a backslash escapes the next character.
#[allow(
    clippy::string_slice,
    reason = "each cut is where `char_indices` found a separator, or right behind it"
)]
fn split_unquoted(text: &str, separator: char) -> Vec<&str> {
    let (mut parts, mut start) = (Vec::new(), 0);
    let (mut quoted, mut escaped) = (false, false);
    for (at, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            _ if c == separator && !quoted => {
                parts.push(&text[start..at]);
                start = at + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

/// Parse an RFC 9110 `Accept` header and return the highest-priority
/// non-wildcard media type, or `None` for `*/*`-only requests.
fn parse_best_media_type(accept: &str) -> Option<DppMediaType> {
    let mut entries: Vec<(String, f32)> = split_unquoted(accept, ',')
        .into_iter()
        .filter_map(|entry| {
            let mut parts = split_unquoted(entry, ';').into_iter();
            let media = parts.next()?.trim().to_owned();
            if media.is_empty() {
                return None;
            }
            let q = parts
                .filter_map(|parameter| parameter.split_once('='))
                .find(|(name, _)| name.trim().eq_ignore_ascii_case("q"))
                .and_then(|(_, q)| q.trim().parse::<f32>().ok())
                // A range holds no NaN, which would leave the entries without an order.
                .filter(|q| (0.0..=1.0).contains(q))
                .unwrap_or(1.0);
            Some((media, q))
        })
        .collect();

    // Sort by q descending; at equal q, explicit types sort before wildcards.
    entries.sort_by(|a, b| {
        b.1.total_cmp(&a.1)
            .then_with(|| a.0.contains('*').cmp(&b.0.contains('*')))
    });

    entries
        .iter()
        .filter(|(m, q)| *q > 0.0 && !m.contains('*'))
        .map(|(m, _)| DppMediaType::parse(m))
        .next()
}
