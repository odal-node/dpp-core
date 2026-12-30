//! The hops more than one product group's schema went through alike.

use serde_json::Value;

use crate::schemas::lens::transform::LensError;

/// A hop that adds only optional fields: the record is already valid at the new
/// version and there is nothing to derive.
///
/// Not redundant. `upcast_str_toward` walks a chain of lenses, and a missing
/// step breaks the whole chain — a document two versions behind cannot reach the
/// current version through a gap, even when the gap itself requires no change.
pub(super) fn pass_through(v: &Value) -> Result<Value, LensError> {
    if !v.is_object() {
        return Err(LensError(
            "product group data must be a JSON object".to_owned(),
        ));
    }
    Ok(v.clone())
}

/// Renames a top-level JSON key to `countryOfOrigin`, leaving every other
/// field untouched. Shared by the country-of-origin naming-unification lenses
/// above — each product group's old key differs, so the key name is a parameter.
fn rename_country_field(v: &Value, old_key: &str) -> Result<Value, LensError> {
    let mut out = v.clone();
    let obj = out
        .as_object_mut()
        .ok_or_else(|| LensError("product_group data must be a JSON object".to_owned()))?;
    if let Some(val) = obj.remove(old_key) {
        obj.insert("countryOfOrigin".to_owned(), val);
    }
    Ok(out)
}

pub(super) fn rename_country_of_production(v: &Value) -> Result<Value, LensError> {
    rename_country_field(v, "countryOfProduction")
}

pub(super) fn rename_country_of_manufacture(v: &Value) -> Result<Value, LensError> {
    rename_country_field(v, "countryOfManufacture")
}

pub(super) fn rename_country_of_manufacturing(v: &Value) -> Result<Value, LensError> {
    rename_country_field(v, "countryOfManufacturing")
}

/// Every product group's hop to the EN 18219 clause 5 identifier: rewrites the
/// record's `gtin` as a scheme 1 `productIdentifier`, in place.
///
/// Shared by all eleven groups because the change is the same one in each — the
/// field is the same, the scheme it maps to is the same, and a per-group copy
/// would be eleven chances to diverge on a transform with no group-specific
/// content.
///
/// **Total, not lossy.** Every record written against a previous version
/// carries a `gtin` — it was required — and a GTIN *is* a scheme 1 identifier,
/// so there is nothing to invent and nothing to drop. A record reaching here
/// without one was never valid against the version it claims, and refusing is
/// the honest answer: the alternative is inventing an identifier for a product.
///
/// The key keeps `gtin`'s position so a diff of the derived view against the
/// original reads as a substitution rather than a move.
pub(super) fn gtin_to_product_identifier(v: &Value) -> Result<Value, LensError> {
    let Some(object) = v.as_object() else {
        return Err(LensError(
            "product group data must be a JSON object".to_owned(),
        ));
    };
    let Some(gtin) = object.get("gtin") else {
        return Err(LensError(
            "this version required a gtin and the record carries none, so there is \
             no scheme 1 identifier to derive and none may be invented"
                .to_owned(),
        ));
    };

    let mut out = serde_json::Map::with_capacity(object.len());
    for (key, value) in object {
        if key == "gtin" {
            out.insert(
                "productIdentifier".to_owned(),
                serde_json::json!({ "scheme": "gs1", "gtin": gtin }),
            );
        } else {
            out.insert(key.clone(), value.clone());
        }
    }
    Ok(Value::Object(out))
}
