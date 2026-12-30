//! `Passport::from_stored`: reading a stored record, upcasting it where a lens
//! bridges the gap, and refusing where none does.

use super::super::*;
use crate::catalog::ProductGroupCatalog;
use crate::error::dpp::DppError;
use crate::product_group::{ProductGroup, ProductGroupData};
use crate::schemas::VersionedSchemaRegistry;
use crate::schemas::lens::LensRegistry;
use semver::Version;

use super::common::make_passport;

fn textile_passport() -> Passport {
    Passport {
        product_group: ProductGroup::Textile,
        product_group_data: Some(ProductGroupData::Textile(Box::new(
            crate::test_support::sample_textile_data(),
        ))),
        schema_version: "1.4.0".into(),
        ..make_passport()
    }
}

#[test]
fn from_stored_reads_current_shape_directly() {
    let passport = textile_passport();
    let doc = serde_json::to_value(&passport).expect("serialise");
    let lenses = LensRegistry::new();
    let catalog = ProductGroupCatalog::new();

    let back = Passport::from_stored(doc, &lenses, &catalog).expect("current shape reads as-is");
    assert_eq!(back.id, passport.id);
    assert_eq!(back.product_group_data, passport.product_group_data);
}

#[test]
fn from_stored_reads_a_schema_valid_battery_with_a_wrong_gtin_check_digit() {
    let passport = Passport {
        product_group: ProductGroup::Battery,
        product_group_data: Some(ProductGroupData::Battery(Box::new(
            crate::test_support::sample_battery_data(),
        ))),
        schema_version: crate::test_support::current_schema_version("battery"),
        ..crate::test_support::sample_passport()
    };
    let mut doc = serde_json::to_value(&passport).expect("serialise");
    doc["productGroupData"]["productIdentifier"]["gtin"] = "09506000134351".into();

    let mut schema_instance = doc["productGroupData"].clone();
    schema_instance
        .as_object_mut()
        .expect("product group data is an object")
        .remove("productGroup");
    assert!(
        VersionedSchemaRegistry::new()
            .validate_strict("battery", &passport.schema_version, &schema_instance)
            .is_ok()
    );
    assert!(
        serde_json::from_value::<Passport>(doc.clone()).is_err(),
        "ordinary input deserialization remains strict"
    );

    let mut back = Passport::from_stored(
        doc.clone(),
        &LensRegistry::new(),
        &ProductGroupCatalog::new(),
    )
    .expect("a schema-valid stored passport remains readable");
    assert_eq!(serde_json::to_value(&back).expect("serialise back"), doc);
    assert!(matches!(
        back.product_group_data.as_ref(),
        Some(ProductGroupData::Unread { .. })
    ));
    let Some(ProductGroupData::Unread { reason, .. }) = back.product_group_data.as_ref() else {
        panic!("the wrong GTIN check digit must be retained as unread")
    };
    assert!(reason.contains("GTIN check digit invalid"), "{reason}");
    assert!(crate::product::ProductIdentity::from_passport(&back).is_none());

    for check in [
        back.check_declared_schema(),
        back.check_mandatory_content(),
        back.check_category_content(),
        back.validate(),
        back.transition_to(crate::status::PassportStatus::Published),
    ] {
        let error = check.expect_err("an unread payload is never a passing verdict");
        assert!(error.to_string().contains("not evaluated"), "{error}");
    }
    let validation = crate::validation::validate_product_group_data(
        back.product_group_data.as_ref().expect("unread data"),
    )
    .expect_err("typed validation cannot pass unread data");
    assert!(
        validation
            .errors
            .iter()
            .any(|error| error.message.contains("not evaluated")),
        "{validation:?}"
    );

    let mut schema_invalid = doc.clone();
    schema_invalid["productGroupData"]["productIdentifier"]["gtin"] = "0950600013435".into();
    assert!(
        Passport::from_stored(
            schema_invalid,
            &LensRegistry::new(),
            &ProductGroupCatalog::new(),
        )
        .is_err(),
        "a payload the recorded schema refuses is still refused"
    );

    let mut envelope_invalid = doc;
    envelope_invalid["manufacturer"] = serde_json::json!(null);
    assert!(
        Passport::from_stored(
            envelope_invalid,
            &LensRegistry::new(),
            &ProductGroupCatalog::new(),
        )
        .is_err(),
        "the fallback does not hide an envelope failure"
    );
}

/// A schema holds the shape of a language tag and not the list of assigned codes, so a stored text
/// can carry a tag the table does not hold, as one would after a code is withdrawn and dropped from
/// it. The record is kept as it was written and stays readable; it is not refused, and the text is
/// not dropped from it.
#[test]
fn from_stored_keeps_a_text_in_a_language_that_is_not_assigned() {
    let passport = Passport {
        product_group: ProductGroup::Battery,
        product_group_data: Some(ProductGroupData::Battery(Box::new(
            crate::test_support::sample_battery_data(),
        ))),
        schema_version: crate::test_support::current_schema_version("battery"),
        ..crate::test_support::sample_passport()
    };
    let mut doc = serde_json::to_value(&passport).expect("serialise");
    doc["productGroupData"]["extinguishingAgent"] =
        serde_json::json!({ "en-IE": "Sand", "zz-IE": "Sand" });

    let back = Passport::from_stored(
        doc.clone(),
        &LensRegistry::new(),
        &ProductGroupCatalog::new(),
    )
    .expect("a schema-valid stored passport remains readable");

    assert_eq!(serde_json::to_value(&back).expect("serialise back"), doc);
    let Some(ProductGroupData::Unread { reason, .. }) = back.product_group_data.as_ref() else {
        panic!("a text in an unassigned language must be retained as unread")
    };
    assert!(reason.contains("zz-IE"), "{reason}");
}

#[test]
fn from_stored_upcasts_a_legacy_country_field() {
    // A real textile 1.1.0 document: the old country-of-origin key, and a bare
    // `gtin` — which is what every record written before 1.3.0 carried, because
    // the schema required one. Both hops of the chain are therefore exercised:
    // 1.1.0 -> 1.2.0 renames the country key, 1.2.0 -> 1.3.0 wraps the GTIN as
    // an EN 18219 scheme 1 identifier.
    //
    // Building it by *relabelling* a current passport is what this used to do,
    // and it stopped being a legacy document the moment the identifier changed
    // shape: it claimed 1.1.0 while carrying 1.3.0's `productIdentifier`, and
    // the lens rightly refused a record with no GTIN to wrap.
    let passport = textile_passport();
    let mut doc = serde_json::to_value(&passport).expect("serialise");
    doc["schemaVersion"] = "1.1.0".into();
    let country = doc["productGroupData"]["countryOfOrigin"].take();
    doc["productGroupData"]["countryOfManufacturing"] = country;
    let gtin = doc["productGroupData"]["productIdentifier"]["gtin"].take();
    doc["productGroupData"]
        .as_object_mut()
        .expect("product group data is an object")
        .remove("productIdentifier");
    doc["productGroupData"]["gtin"] = gtin;

    let lenses = LensRegistry::new();
    let catalog = ProductGroupCatalog::new();
    let back = Passport::from_stored(doc, &lenses, &catalog)
        .expect("the registered lens bridges 1.1.0 -> 1.2.0");

    let Some(ProductGroupData::Textile(textile)) = back.product_group_data else {
        panic!("expected textile product_group data");
    };
    assert_eq!(textile.country_of_origin, "PT");
}

#[test]
fn from_stored_upcasts_a_legacy_battery_with_an_integral_float_count() {
    let passport = Passport {
        product_group: ProductGroup::Battery,
        product_group_data: Some(ProductGroupData::Battery(Box::new(
            crate::test_support::sample_battery_data(),
        ))),
        schema_version: "2.6.0".into(),
        ..make_passport()
    };
    let mut doc = serde_json::to_value(passport).expect("serialise");
    doc["productGroupData"] = serde_json::json!({
        "productGroup": "battery",
        "gtin": "09506000134352",
        "batteryChemistry": "LFP",
        "nominalVoltageV": 3.2,
        "nominalCapacityAh": 100.0,
        "co2ePerUnitKg": 85.4,
        "batteryType": "ev",
        "expectedLifetimeCycles": 7.0
    });

    let mut payload = doc["productGroupData"].clone();
    payload
        .as_object_mut()
        .expect("product-group data is an object")
        .remove("productGroup");
    let version = Version::parse("2.6.0").expect("valid schema version");
    assert!(
        crate::schemas::VersionedSchemaRegistry::new()
            .validate("battery", &version, &payload)
            .is_ok(),
        "the legacy draft-07 schema accepts 7.0 as an integer"
    );
    assert!(
        serde_json::from_value::<Passport>(doc.clone()).is_err(),
        "the old bare gtin shape requires the registered lens before typed deserialization"
    );

    let back = Passport::from_stored(doc, &LensRegistry::new(), &ProductGroupCatalog::new())
        .expect("the legacy lens and typed read accept the integral float");
    let Some(ProductGroupData::Battery(battery)) = back.product_group_data else {
        panic!("expected battery product-group data");
    };
    assert_eq!(battery.expected_lifetime_cycles, Some(7));
}

#[test]
fn from_stored_refuses_a_gap_no_lens_bridges() {
    // A document recorded at a version no lens leaves must fail loudly and
    // typed — not panic, and not silently pass through as if it were current.
    //
    // The version is one this build has never served. Pointing this at a real
    // unbridged version instead couples a test about refusal semantics to the
    // registry's lens coverage, so legitimately bridging that version fails a
    // test that was never about it — which is what happened when textile
    // 1.0.0 -> 1.1.0 was added and this test still named 1.0.0.
    let passport = textile_passport();
    let mut doc = serde_json::to_value(&passport).expect("serialise");
    doc["schemaVersion"] = "0.9.0".into();
    let country = doc["productGroupData"]["countryOfOrigin"].take();
    doc["productGroupData"]["countryOfManufacturing"] = country;

    let lenses = LensRegistry::new();
    let catalog = ProductGroupCatalog::new();
    let err = Passport::from_stored(doc, &lenses, &catalog)
        .expect_err("no lens chain reaches the current version from 0.9.0");
    assert!(
        matches!(err, DppError::SchemaIncompatible(_)),
        "expected a typed SchemaIncompatible refusal, got: {err}"
    );
}

#[test]
fn from_stored_surfaces_a_same_version_mismatch_as_serialisation() {
    // schemaVersion already matches current, so there is no version gap to
    // blame — a genuine shape mismatch, not a compatibility question.
    let passport = textile_passport();
    let mut doc = serde_json::to_value(&passport).expect("serialise");
    doc["productGroupData"]
        .as_object_mut()
        .unwrap()
        .remove("productIdentifier");

    let lenses = LensRegistry::new();
    let catalog = ProductGroupCatalog::new();
    let err = Passport::from_stored(doc, &lenses, &catalog)
        .expect_err("productIdentifier is required and there is no version gap to bridge");
    assert!(
        matches!(err, DppError::Serialisation(_)),
        "expected a typed Serialisation error, got: {err}"
    );
}

/// Data this build cannot read is kept as it is only when the schema it was written under
/// accepts it. Data that schema refuses too is not a passport from another time.
#[test]
fn from_stored_refuses_unreadable_data_its_own_schema_refuses() {
    let passport = Passport {
        product_group: ProductGroup::Battery,
        product_group_data: Some(ProductGroupData::Battery(Box::new(
            crate::test_support::sample_battery_data(),
        ))),
        schema_version: crate::test_support::current_schema_version("battery"),
        ..crate::test_support::sample_passport()
    };
    let mut doc = serde_json::to_value(&passport).expect("serialise");
    doc["productGroupData"]["nominalVoltageV"] = "plenty".into();

    let error = Passport::from_stored(doc, &LensRegistry::new(), &ProductGroupCatalog::new())
        .expect_err("a voltage is a number in every version");
    assert!(matches!(error, DppError::Serialisation(_)), "{error}");
}

/// A document written before passports had versions is the first version of its passport.
#[test]
fn from_stored_reads_a_document_without_a_version_as_the_first() {
    let mut doc = serde_json::to_value(textile_passport()).expect("serialise");
    doc.as_object_mut().expect("an object").remove("version");

    let read = Passport::from_stored(doc, &LensRegistry::new(), &ProductGroupCatalog::new())
        .expect("reads");
    assert_eq!(read.version, 1);
}

/// A document carrying a removed envelope key is refused, not silently emptied.
///
/// This is the case the check exists for, and it is the one a plain deserialize
/// cannot catch: `Passport` sets no `deny_unknown_fields`, so serde ignores
/// `parentPassportRef` and hands back a passport whose `derived_from` is empty.
/// The control assertion below proves that is still what serde does — without
/// it, this test would keep passing against a build where the guard had been
/// deleted and something else happened to reject the document.
#[test]
fn from_stored_refuses_a_removed_envelope_key() {
    let passport = textile_passport();
    let mut doc = serde_json::to_value(&passport).expect("serialise");
    doc.as_object_mut().expect("object").insert(
        "parentPassportRef".to_owned(),
        serde_json::json!({
            "uri": "https://id.example/dpp/predecessor",
            "publicJwsHash": "0".repeat(64),
        }),
    );

    // Control: serde alone accepts it and drops the edge.
    let lenient: Passport =
        serde_json::from_value(doc.clone()).expect("serde ignores unknown keys");
    assert!(
        lenient.derived_from.is_empty(),
        "control: a plain deserialize is expected to silently lose the edge"
    );

    let err = Passport::from_stored(doc, &LensRegistry::new(), &ProductGroupCatalog::new())
        .expect_err("a removed envelope key must be refused");

    match err {
        DppError::RemovedEnvelopeKey {
            removed,
            replacement,
        } => {
            assert_eq!(removed, "parentPassportRef");
            assert_eq!(replacement, "derivedFrom");
        }
        other => panic!("expected RemovedEnvelopeKey, got: {other:?}"),
    }
}

/// Every replacement named in `REMOVED_ENVELOPE_KEYS` must be a key the struct
/// actually emits, and every removed key must not be.
///
/// The list is strings on both sides. A replacement that no longer exists sends
/// an operator to a field that is not there, and a "removed" key that is in fact
/// still live would refuse every document that legitimately carries it.
#[test]
fn removed_envelope_keys_name_real_replacements() {
    assert!(
        !REMOVED_ENVELOPE_KEYS.is_empty(),
        "the list is permanent; entries are never pruned"
    );

    for &(removed, replacement) in REMOVED_ENVELOPE_KEYS {
        assert!(
            PASSPORT_WIRE_KEYS.contains(&replacement),
            "`{replacement}` is offered as the replacement for `{removed}` but is not a wire key"
        );
        assert!(
            !PASSPORT_WIRE_KEYS.contains(&removed),
            "`{removed}` is listed as removed but the struct still emits it"
        );
    }
}
