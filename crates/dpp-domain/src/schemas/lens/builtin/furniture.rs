//! How a `furniture` document written under an earlier schema version is read under a later one.

use semver::Version;
use serde_json::Value;

use super::shared::{gtin_to_product_identifier, rename_country_of_manufacture};
use crate::schemas::lens::transform::{Lens, LensError};

pub(super) fn lenses() -> Vec<Lens> {
    vec![
        Lens::new(
            "furniture",
            Version::new(1, 0, 0),
            Version::new(1, 1, 0),
            false,
            "Cross-product_group naming consistency: renames countryOfManufacture to \
             countryOfOrigin. Pure rename, no information lost.",
            rename_country_of_manufacture,
        ),
        Lens::new(
            "furniture",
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
            "furniture",
            Version::new(1, 1, 0),
            Version::new(1, 2, 0),
            false,
            "ESPR Working Plan 2025-2030 v1.2.0: productType no longer admits `mattress` \
             — the plan selects mattresses as a product group of their own, ranked and \
             dated separately. A furniture record declaring `mattress` describes a \
             product this group no longer covers, and there is no furniture type to \
             substitute, so the hop refuses rather than silently reclassifying it.",
            furniture_v1_1_to_v1_2,
        ),
    ]
}

/// Furniture `v1.1.0 → v1.2.0`: refuses a record whose `productType` is
/// `mattress`, which v1.2.0 removed.
///
/// Refusing rather than guessing: a mattress is not a furniture type any more, and no other value
/// describes the same product. Every other record passes through whole, so nothing is lost.
fn furniture_v1_1_to_v1_2(v: &Value) -> Result<Value, LensError> {
    let Some(object) = v.as_object() else {
        return Err(LensError(
            "furniture product group data must be a JSON object".to_owned(),
        ));
    };
    if object.get("productType").and_then(Value::as_str) == Some("mattress") {
        return Err(LensError(
            "productType is 'mattress', which v1.2.0 removed because the ESPR \
             working plan ranks mattresses as their own product group; no \
             furniture type describes this product and none may be substituted"
                .to_owned(),
        ));
    }
    Ok(v.clone())
}
