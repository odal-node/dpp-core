//! ProductGroup-data validation: JSON Schema (via the versioned registry) plus the rules
//! between fields that each product group states in its own file.

use std::sync::OnceLock;

use semver::Version;

use super::validator::ProductGroupValidatorRegistry;
use crate::catalog::ProductGroupCatalog;
use crate::error::DppError;
use crate::field_error::{FieldError, ValidationErrors, refuse_non_finite};
use crate::passport::Passport;
use crate::product_group::ProductGroupData;
use crate::schemas::VersionedSchemaRegistry;

/// The embedded schema registry, built once.
pub(super) fn default_registry() -> &'static VersionedSchemaRegistry {
    static REGISTRY: OnceLock<VersionedSchemaRegistry> = OnceLock::new();
    REGISTRY.get_or_init(VersionedSchemaRegistry::new)
}

/// The embedded product group catalog, built once.
pub(super) fn default_catalog() -> &'static ProductGroupCatalog {
    static CATALOG: OnceLock<ProductGroupCatalog> = OnceLock::new();
    CATALOG.get_or_init(ProductGroupCatalog::new)
}

/// Validate `product_group_data` against the appropriate JSON Schema and any
/// product group-specific cross-field rules (e.g. fibre composition sum).
///
/// The JSON-Schema step resolves against the crate's **embedded** schema
/// registry and catalog (built once at first use). Schemas registered at
/// runtime into a separate [`VersionedSchemaRegistry`] are not visible here —
/// validate those through that registry directly (its fail-closed
/// `validate_strict`).
///
/// A product group with no typed variant in this build is still validated against its
/// embedded schema if the catalog has one. It is a **hard error** only when the
/// product group is unknown to the catalog too — pass a [`ProductGroupValidatorRegistry`]
/// via [`validate_product_group_data_with_registry`] to handle product groups added after
/// this crate was released.
///
/// # Errors
///
/// Returns `ValidationErrors` listing every failing field when validation
/// fails. The `Ok(())` path means the data is structurally valid.
pub fn validate_product_group_data(
    product_group_data: &ProductGroupData,
) -> Result<(), ValidationErrors> {
    validate_product_group_data_with_registry(
        product_group_data,
        &ProductGroupValidatorRegistry::default(),
    )
}

/// Like [`validate_product_group_data`] but accepts a runtime validator registry.
///
/// For an untyped product group, validates against the embedded schema for **that
/// product group's own key** when the catalog has one, and additionally against any
/// validator registered under the same key in `registry`. The key is preserved
/// through deserialization, so dispatch is by name rather than by a literal
/// `"other"`.
///
/// A hard error only when there is **neither** — a product group this build has never
/// heard of, with nothing to check it against.
pub fn validate_product_group_data_with_registry(
    product_group_data: &ProductGroupData,
    registry: &ProductGroupValidatorRegistry,
) -> Result<(), ValidationErrors> {
    validate_data(product_group_data, None, registry)
}

/// [`validate_product_group_data_with_registry`], against the schema of the version `declared`,
/// or of the current one where nothing is declared.
fn validate_data(
    product_group_data: &ProductGroupData,
    declared: Option<&str>,
    registry: &ProductGroupValidatorRegistry,
) -> Result<(), ValidationErrors> {
    let mut errors: Vec<FieldError> = Vec::new();
    if let ProductGroupData::Unread { reason, .. } = product_group_data {
        errors.push(FieldError {
            field: "/productGroupData".to_owned(),
            message: format!(
                "not evaluated: this build could not deserialize the stored payload as typed data: {reason}"
            ),
        });
    } else if let ProductGroupData::Other(unmodelled) = product_group_data {
        // Dispatch by the product group's own key, not by a literal "other": the key
        // survives deserialization precisely so a product group with no typed variant
        // in this build can still be handled by name.
        //
        // Delegated to `validate_raw` rather than going straight to
        // `registry`, so an untyped product group still gets the **embedded** schema
        // when the catalog has one. Those two facts are independent: a schema
        // ships as a data file, a typed variant is Rust code, and a product group can
        // have the first without the second. Checking only `registry` rejected
        // every such product group outright — which is the opposite of what the open
        // product group lane is for, and would have turned removing a typed lane into
        // a hard regression for any product group whose schema we already ship.
        if let Err(ve) = validate_raw(
            unmodelled.product_group(),
            &product_group_data_instance(product_group_data),
            declared,
            registry,
        ) {
            errors.extend(ve.errors);
        }
    } else {
        errors.extend(refuse_non_finite(|wanted| {
            product_group_data.numbers(wanted)
        }));
        let group = product_group_data.product_group();
        let instance = product_group_data_instance(product_group_data);
        let mut refused = Vec::new();
        embedded_schema_errors(group.catalog_key(), declared, &instance, &mut refused);
        if !refused.is_empty() && !fits_a_later_minor(group.catalog_key(), declared, &instance) {
            errors.extend(refused);
        }
        errors.extend(product_group_data.cross_field_errors());
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ValidationErrors { errors })
    }
}

/// Validate raw product group JSON using the embedded schema registry and any
/// runtime cross-field validator.
///
/// This is the extension point for the plugin host: when a plugin produces a
/// DPP with a product group key not present in the compile-time `ProductGroupData` enum,
/// pass the raw JSON through this function with an appropriate
/// `ProductGroupValidatorRegistry`.
///
/// Validation steps:
/// 1. JSON Schema — resolved via the embedded [`ProductGroupCatalog`] and
///    [`VersionedSchemaRegistry`] (for product groups with a registered schema).
/// 2. Cross-field — dispatched to `registry.get(product_group_key)` when present.
/// 3. Hard error — if neither a schema nor a registered validator exists for
///    `product_group_key`.
pub fn validate_raw_product_group_data(
    product_group_key: &str,
    data: &serde_json::Value,
    registry: &ProductGroupValidatorRegistry,
) -> Result<(), ValidationErrors> {
    validate_raw(product_group_key, data, None, registry)
}

fn validate_raw(
    product_group_key: &str,
    data: &serde_json::Value,
    declared: Option<&str>,
    registry: &ProductGroupValidatorRegistry,
) -> Result<(), ValidationErrors> {
    let mut errors: Vec<FieldError> = Vec::new();
    let has_schema = embedded_schema_errors(product_group_key, declared, data, &mut errors);

    match registry.get(product_group_key) {
        Some(v) => {
            if let Err(field_errors) = v.validate(data) {
                errors.extend(field_errors);
            }
        }
        None if !has_schema => {
            errors.push(FieldError {
                field: "/productGroup".to_owned(),
                message: format!(
                    "unknown product_group \"{product_group_key}\": no JSON schema or cross-field validator registered"
                ),
            });
        }
        None => {}
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(ValidationErrors { errors })
    }
}

/// The version of `key`'s schema to hold data to: the one `declared`, where the embedded registry
/// has it, and the current one otherwise. `None` when the catalog does not know `key`.
pub(super) fn schema_version_for<'a>(key: &str, declared: Option<&'a str>) -> Option<&'a str> {
    let current = default_catalog().current_schema_version(key)?;
    let known = |version: &&str| {
        version
            .parse::<Version>()
            .is_ok_and(|version| default_registry().get(key, &version).is_some())
    };
    Some(declared.filter(known).unwrap_or(current))
}

/// Whether `instance` has the form of a later version than the `declared` one, of the same major
/// version.
///
/// `Passport::from_stored` converts an old document to the first form the types have, a bare
/// `gtin` to a `productIdentifier` for example, and the passport keeps the version it declares.
/// Such data is as valid as it was. The next major version is another matter: a passport that
/// states its forms has to declare it.
fn fits_a_later_minor(key: &str, declared: Option<&str>, instance: &serde_json::Value) -> bool {
    let Some(declared) = declared.and_then(|version| version.parse::<Version>().ok()) else {
        return false;
    };
    let registry = default_registry();
    let mut later = registry.versions_for(key).into_iter();
    later.any(|version| {
        version.major == declared.major
            && *version > declared
            && registry.validate(key, version, instance).is_ok()
    })
}

/// Validate `instance` against the embedded schema [`schema_version_for`] picks,
/// and say whether the catalog has a schema for `key` at all.
///
/// The one home for this rule, which both the typed and the untyped path need:
/// a catalog entry whose current version will not parse is a misconfiguration,
/// so it is reported rather than treated as "no schema". Two copies of a
/// fail-closed rule are two chances for one of them to start failing open.
fn embedded_schema_errors(
    key: &str,
    declared: Option<&str>,
    instance: &serde_json::Value,
    errors: &mut Vec<FieldError>,
) -> bool {
    // No catalog entry (e.g. an unmodelled product group) → no schema.
    let Some(version_str) = schema_version_for(key, declared) else {
        return false;
    };
    match version_str.parse::<Version>() {
        Ok(version) => {
            if let Err(ve) = default_registry().validate(key, &version, instance) {
                errors.extend(ve.errors);
            }
        }
        Err(_) => errors.push(FieldError {
            field: "/schemaVersion".to_owned(),
            message: format!(
                "product_group '{key}' has an invalid current schema version '{version_str}'"
            ),
        }),
    }
    true
}

/// The JSON the schema expects: the inner product group fields without the `"productGroup"`
/// discriminant tag that `ProductGroupData` serialises (schemas forbid extra props).
pub(super) fn product_group_data_instance(
    product_group_data: &ProductGroupData,
) -> serde_json::Value {
    let mut value =
        serde_json::to_value(product_group_data).expect("ProductGroupData serializes to Value");
    if let Some(obj) = value.as_object_mut() {
        obj.remove("productGroup");
    }
    value
}

/// Validate a passport completely: its own invariants, schema conformance of its
/// product-group data, and the operator's statements about personal data.
///
/// The third half is [`super::check_personal_data`]: a field the schema marks as
/// able to hold personal data is refused here, before anything is stored or
/// signed, unless the passport states what is held about it.
///
/// The data is held to the schema version the passport **declares**, where this build has it.
/// A draft of an earlier version is written again when it is edited, and a published passport of
/// one when its status changes. Neither is moved to a later version for that. One that is so old
/// that reading it converts its data is held to the form it was converted to, within the same major
/// version. [`validate_product_group_data`] has no passport to ask, so it holds data to the current
/// version.
///
/// This is the pairing [`Passport::validate`] used to do alone, split because
/// the two halves are not the same kind of check.
///
/// [`Passport::validate`] is the aggregate stating what must be true of itself —
/// a non-empty product name, a well-formed schema version, a repairability score
/// inside its range. It needs nothing but the record, so it runs on every target
/// and never fails for a reason outside the passport.
///
/// Schema conformance needs the versioned registry, which reaches `jsonschema`
/// and through it a blocking HTTP client. An aggregate that cannot state its own
/// invariants without a network stack in its dependency tree is the wrong shape,
/// and the `#[cfg(not(target_arch = "wasm32"))]` that used to sit inside
/// `validate` was that fact showing through as a conditional rather than as a
/// boundary.
///
/// Callers wanting both — the publish path — want this. Callers wanting only the
/// record's own consistency want [`Passport::validate`].
pub fn validate_passport(passport: &Passport) -> Result<(), DppError> {
    let mut errors = match passport.validate() {
        Ok(()) => Vec::new(),
        Err(DppError::Validation(ve)) => ve.errors,
        Err(other) => return Err(other),
    };

    if let Some(ref data) = passport.product_group_data
        && let Err(ve) = validate_data(
            data,
            Some(&passport.schema_version),
            &ProductGroupValidatorRegistry::default(),
        )
    {
        errors.extend(ve.errors);
    }

    errors.extend(super::check_personal_data(passport));

    if errors.is_empty() {
        Ok(())
    } else {
        Err(DppError::Validation(ValidationErrors { errors }))
    }
}
