//! What a data carrier link names, as far as a header needs it.

use dpp_rules::common::identifier::is_absolute_web_url;

use crate::catalog::Granularity;

/// The level at which `link`, a GS1 Digital Link, names `gtin`, or `None` when it does not
/// or is no web address.
///
/// The path is read and nothing else: `01` and the GTIN, then a key and its value, in
/// pairs. A serial (`21`) names one item, a lot (`10`) without one a batch, and neither
/// the model. The lot and the serial themselves are not compared with the passport's.
pub(super) fn level_of(link: &str, gtin: &str) -> Option<Granularity> {
    if !is_absolute_web_url(link) {
        return None;
    }
    let address = link.split(['?', '#']).next()?;
    // The scheme, the empty piece between the two slashes and the host come first.
    let segments: Vec<&str> = address.split('/').skip(3).collect();
    let at = segments.windows(2).position(|pair| pair == ["01", gtin])?;
    let names = |key: &str| {
        segments[at + 2..]
            .as_chunks::<2>()
            .0
            .iter()
            .any(|[name, value]| *name == key && !value.is_empty())
    };
    Some(if names("21") {
        Granularity::Item
    } else if names("10") {
        Granularity::Batch
    } else {
        Granularity::Model
    })
}
