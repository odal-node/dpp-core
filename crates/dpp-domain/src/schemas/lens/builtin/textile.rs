//! How a `textile` document written under an earlier schema version is read under a later one.

use semver::Version;

use super::shared::{gtin_to_product_identifier, pass_through, rename_country_of_manufacturing};
use crate::schemas::lens::transform::Lens;

pub(super) fn lenses() -> Vec<Lens> {
    vec![
        Lens::new(
            "textile",
            Version::new(1, 0, 0),
            Version::new(1, 1, 0),
            false,
            "v1.1.0 adds sixteen optional fields (SCIP/SVHC disclosure, per-fibre \
             origin, durability, microplastic shedding) and changes nothing that \
             already existed: the two versions declare identical `required` lists \
             and v1.1.0 removes no property. Purely additive, so the document \
             passes through untouched — but the lens must exist, because a chain \
             cannot cross a gap, and without it a v1.0.0 document has no path to \
             the current version and cannot be read at all.",
            pass_through,
        ),
        Lens::new(
            "textile",
            Version::new(1, 1, 0),
            Version::new(1, 2, 0),
            false,
            "Cross-product_group naming consistency: renames countryOfManufacturing to \
             countryOfOrigin. Pure rename, no information lost.",
            rename_country_of_manufacturing,
        ),
        Lens::new(
            "textile",
            Version::new(1, 2, 0),
            Version::new(1, 3, 0),
            false,
            "EN 18219:2026 clause 5.1: the unique product identifier becomes a union of the \
             clause 5 schemes, so a GTIN is no longer structurally required. A record \
             written against the previous version carried one, which is exactly a \
             scheme 1 identifier, so this hop wraps it rather than asking for anything \
             the record does not already have. Lossless and total.",
            gtin_to_product_identifier,
        ),
        Lens::new(
            "textile",
            Version::new(1, 3, 0),
            Version::new(1, 4, 0),
            false,
            "v1.4.0 marks repairHistoryUrl as able to hold personal data and changes no \
             shape, so the document passes through untouched. The mark governs what may \
             be written from now on; a v1.3.0 record was written before it and is \
             carried forward as it stands.",
            pass_through,
        ),
    ]
}
