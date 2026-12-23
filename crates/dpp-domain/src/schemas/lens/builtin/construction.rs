//! How a `construction` document written under an earlier schema version is read under a later one.

use semver::Version;

use super::shared::{gtin_to_product_identifier, rename_country_of_manufacture};
use crate::schemas::lens::transform::Lens;

pub(super) fn lenses() -> Vec<Lens> {
    vec![
        Lens::new(
            "construction",
            Version::new(1, 0, 0),
            Version::new(1, 1, 0),
            false,
            "Cross-product_group naming consistency: renames countryOfManufacture to \
             countryOfOrigin. Pure rename, no information lost.",
            rename_country_of_manufacture,
        ),
        Lens::new(
            "construction",
            Version::new(1, 1, 0),
            Version::new(1, 2, 0),
            false,
            "EN 18219:2026 clause 5.1: the unique product identifier becomes a union of the \
             clause 5 schemes, so a GTIN is no longer structurally required. A record \
             written against the previous version carried one, which is exactly a \
             scheme 1 identifier, so this hop wraps it rather than asking for anything \
             the record does not already have. Lossless and total.",
            gtin_to_product_identifier,
        ),
    ]
}
