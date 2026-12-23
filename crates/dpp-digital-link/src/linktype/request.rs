//! Resolution request and HTTP `Accept`-header media-type negotiation.

use dpp_domain::Audience;

use super::media_type::DppMediaType;
use super::vocabulary::Gs1LinkType;

/// A parsed resolution request combining the Digital Link with negotiation hints.
#[derive(Debug, Clone)]
pub struct ResolutionRequest {
    /// The requested link type (from `?linkType=` query parameter).
    pub link_type: Option<Gs1LinkType>,
    /// The requested media type (from `Accept` header).
    pub media_type: Option<DppMediaType>,
    /// The requesting audience (from authentication / credential).
    /// `None` means public access.
    pub audience: Option<Audience>,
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
            audience: None,
        }
    }
}

/// Parse an RFC 9110 `Accept` header and return the highest-priority
/// non-wildcard media type, or `None` for `*/*`-only requests.
fn parse_best_media_type(accept: &str) -> Option<DppMediaType> {
    let mut entries: Vec<(String, f32)> = accept
        .split(',')
        .filter_map(|entry| {
            let mut parts = entry.split(';');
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
