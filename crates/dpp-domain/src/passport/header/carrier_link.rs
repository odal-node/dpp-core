//! What a data carrier link names, as far as a header needs it.

use crate::catalog::Granularity;

/// The level at which `link`, a GS1 Digital Link, names `gtin`, or `None` when it does not.
///
/// The path is read and nothing else: `01` and the GTIN, then a key and its value, in
/// pairs. A serial (`21`) names one item, a lot (`10`) without one a batch, and neither
/// the model. The lot and the serial themselves are not compared with the passport's.
pub(super) fn level_of(link: &str, gtin: &str) -> Option<Granularity> {
    let path = link.split(['?', '#']).next()?;
    let segments: Vec<&str> = path.split('/').collect();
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
