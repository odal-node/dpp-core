//! How a `electronics` document written under an earlier schema version is read under a later one.

use semver::Version;
use serde_json::Value;

use super::shared::{gtin_to_product_identifier, pass_through};
use crate::schemas::lens::transform::{Lens, LensError};

pub(super) fn lenses() -> Vec<Lens> {
    vec![
        Lens::new(
            "electronics",
            Version::new(1, 1, 0),
            Version::new(1, 2, 0),
            false,
            "Regulation (EU) 2023/1670 Art. 1(1) v1.2.0: productCategory is narrowed to the \
             four device types the regulation actually enumerates (smartphone, other mobile \
             phone, cordless phone, slate tablet). A v1.1.0 record declaring one of the seven \
             removed values has no lawful category to upgrade into, so this hop refuses.",
            electronics_v1_1_to_v1_2,
        ),
        Lens::new(
            "electronics",
            Version::new(1, 3, 0),
            Version::new(1, 4, 0),
            false,
            "EN 18219:2026 clause 5.1: the unique product identifier becomes a union of the \
             clause 5 schemes, so a GTIN is no longer structurally required. A record \
             written against the previous version carried one, which is exactly a \
             scheme 1 identifier, so this hop wraps it rather than asking for anything \
             the record does not already have. Lossless and total.",
            gtin_to_product_identifier,
        ),
        Lens::new(
            "electronics",
            Version::new(1, 4, 0),
            Version::new(1, 5, 0),
            false,
            "v1.5.0 labels the name and countryOfOrigin of a critical raw material \
             restricted, as the criticalRawMaterials array that holds them is. It \
             changes no shape and no audience's view, because the serving filter \
             already withheld the array whole, so the document passes through untouched.",
            pass_through,
        ),
        Lens::new(
            "electronics",
            Version::new(1, 5, 0),
            Version::new(1, 6, 0),
            false,
            "v1.6.0 declares date-time as the format of firmwareUpdateUntil, the field the \
             typed model reads as a full timestamp. It changes no shape. A value the new \
             format refuses could not be read as the typed data under v1.5.0 either, so the \
             document passes through untouched.",
            pass_through,
        ),
        // ── Gaps that predate the identifier change and it exposed ─────────
        //
        // Each of these three hops was missing from the catalogue already. They
        // did no harm while a record's shape happened to survive the jump, and
        // `every_frozen_document_still_reads_through_from_stored` only fails on
        // a version whose *final* hop is missing — so a broken middle stayed
        // invisible until the identifier swap made the last hop mandatory for
        // every group. Adding them is not part of EN 18219; it is the debt the
        // swap surfaced.
        Lens::new(
            "electronics",
            Version::new(1, 0, 0),
            Version::new(1, 1, 0),
            false,
            "Regulation (EU) 2023/1669 v1.1.0: repairabilityScore becomes the structured \
             {overall, criteria} shape. A v1.0.0 record declaring the bare number it \
             specified is rewritten into that shape; one omitting the optional field \
             passes through, which is every record this crate ever produced, since the \
             Rust type never emitted the bare form.",
            electronics_v1_0_to_v1_1,
        ),
        Lens::new(
            "electronics",
            Version::new(1, 2, 0),
            Version::new(1, 3, 0),
            false,
            "Regulation (EU) 2023/1669 Annex IV point 5 v1.3.0: adds \
             repairabilityIndexInputs and indexScopeExclusion, both optional. Nothing \
             to carry forward — a v1.2.0 record is a v1.3.0 record that declares \
             neither, and declaring neither is a lawful answer rather than a gap.",
            pass_through,
        ),
    ]
}

/// Electronics `v1.0.0 → v1.1.0`: rewrites a bare-number `repairabilityScore`
/// into the structured `{ overall, criteria }` shape v1.1.0 specifies.
///
/// The field is optional, and this crate's type never produced the bare form —
/// v1.0.0 declared it and the Rust struct did not follow. So the common case is
/// a record that simply has no score, which passes straight through.
fn electronics_v1_0_to_v1_1(v: &Value) -> Result<Value, LensError> {
    let Some(object) = v.as_object() else {
        return Err(LensError(
            "electronics product group data must be a JSON object".to_owned(),
        ));
    };
    let mut out = object.clone();
    if let Some(score) = object.get("repairabilityScore")
        && let Some(overall) = score.as_f64()
    {
        out.insert(
            "repairabilityScore".to_owned(),
            serde_json::json!({ "overall": overall }),
        );
    }
    Ok(Value::Object(out))
}

/// Electronics `v1.1.0 → v1.2.0`: passes every field through unchanged.
/// Refuses, rather than dropping or substituting the record's own category,
/// when `productCategory` is not one of the four device types Regulation
/// (EU) 2023/1670 Art. 1(1) actually enumerates — a record declaring
/// `laptop`, `tv`, or any of the other removed values was written against a
/// category this product group never had a lawful basis for, and there is no value
/// to substitute that would not misdescribe the product.
fn electronics_v1_1_to_v1_2(v: &Value) -> Result<Value, LensError> {
    const VALID: [&str; 4] = [
        "smartphone",
        "other-mobile-phone",
        "cordless-phone",
        "tablet",
    ];
    let obj = v.as_object().ok_or_else(|| {
        LensError("electronics product_group data must be a JSON object".to_owned())
    })?;
    match obj.get("productCategory") {
        Some(Value::String(s)) if VALID.contains(&s.as_str()) => Ok(v.clone()),
        _ => Err(LensError(
            "productCategory is not one of the four device types Regulation (EU) 2023/1670 \
             Art. 1(1) enumerates (smartphone, other-mobile-phone, cordless-phone, tablet); \
             this record predates the narrowing and cannot be upgraded"
                .to_owned(),
        )),
    }
}
