//! The schema and the Rust types agree on what the model-level values hold: the discharge
//! C-rate, the identification elements, the certified energy, the power-to-energy ratio, the
//! initial self-discharge rate and the third-party assurances.
//!
//! Each case is judged twice, by the current battery schema and by the type that reads it.
//! Where the schema refuses a figure the type reads (a negative number, a blank text, a key
//! the type does not know), the schema is the strict side, which is the safe direction: a
//! document that validates is one the type reads.

#![cfg(not(target_arch = "wasm32"))]

use serde_json::{Value, json};

use super::typed_values::{battery_with, schema_accepts};
use crate::document::DocumentList;
use crate::product_group::{BatteryData, SelfDischargeRate};

/// The battery read by the type, and judged by the schema, with `member` at `key`.
fn judged(key: &str, member: &Value) -> (bool, bool) {
    let battery = battery_with(key, member.clone());
    (
        schema_accepts(&battery),
        serde_json::from_value::<BatteryData>(battery).is_ok(),
    )
}

/// What the schema accepts the type reads.
fn schema_is_the_strict_side(key: &str, member: &Value) {
    let (by_schema, by_type) = judged(key, member);
    assert!(
        !by_schema || by_type,
        "{key}: the schema accepts what the type refuses: {member}"
    );
}

#[test]
fn a_model_level_figure_is_a_number_that_is_not_negative() {
    for key in [
        "cycleLifeDischargeCRate",
        "certifiedUsableEnergyKwh",
        "powerToEnergyRatioWPerWh",
    ] {
        for (member, accepted) in [
            (json!(null), true),
            (json!(0), true),
            (json!(0.5), true),
            (json!(2500.25), true),
            (json!(-0.1), false),
            (json!("1"), false),
            (json!(true), false),
            (json!([1]), false),
        ] {
            let (by_schema, by_type) = judged(key, &member);
            assert_eq!(by_schema, accepted, "{key}: {member}");
            // The type reads any number, so it differs from the schema only on the sign.
            if member.is_number() {
                assert!(by_type, "{key}: {member}");
            } else {
                assert_eq!(by_type, accepted, "{key}: {member}");
            }
        }
    }
}

/// A text states something or is absent. The schema refuses a blank one, as the content gate
/// treats it as absent; the type reads text as it is.
#[test]
fn an_identification_element_is_text_that_says_something() {
    for key in ["batteryProductNumber", "batteryOtherIdentificationElement"] {
        for (member, accepted) in [
            (json!(null), true),
            (json!("PN-4680"), true),
            (json!(" PN 4680 "), true),
            (json!(""), false),
            (json!(" "), false),
            (json!("\t\n"), false),
            (json!("\u{a0}"), false),
            (json!(7), false),
        ] {
            let (by_schema, _) = judged(key, &member);
            assert_eq!(by_schema, accepted, "{key}: {member}");
            schema_is_the_strict_side(key, &member);
        }
    }
}

#[test]
fn the_schema_and_the_type_agree_on_what_a_self_discharge_rate_holds() {
    let key = "initialSelfDischargeRate";
    for (member, accepted) in [
        (json!(null), true),
        (json!({ "value": 1.2, "unit": "percentPerMonth" }), true),
        (json!({ "value": 14, "unit": "percentPerYear" }), true),
        (json!({ "value": 0, "unit": "percentPerYear" }), true),
        // The unit is required, and closed.
        (json!({ "value": 1.2 }), false),
        (json!({ "value": 1.2, "unit": null }), false),
        (json!({ "value": 1.2, "unit": "percentPerWeek" }), false),
        (json!({ "value": 1.2, "unit": "PercentPerMonth" }), false),
        (json!({ "unit": "percentPerMonth" }), false),
        (json!({ "value": "1.2", "unit": "percentPerMonth" }), false),
        (json!({ "value": null, "unit": "percentPerMonth" }), false),
        (json!(1.2), false),
        (json!([]), false),
    ] {
        let (by_schema, by_type) = judged(key, &member);
        assert_eq!(by_schema, accepted, "{member}");
        assert_eq!(
            by_type,
            accepted,
            "{member}: {:?}",
            serde_json::from_value::<SelfDischargeRate>(member.clone()).err()
        );
    }
    // A negative rate and a key the type does not know are refused by the schema and read by
    // the type: the type is the lenient side.
    for member in [
        json!({ "value": -0.1, "unit": "percentPerMonth" }),
        json!({ "value": 1.2, "unit": "percentPerMonth", "extra": 1 }),
    ] {
        let (by_schema, by_type) = judged(key, &member);
        assert!(!by_schema, "{member}");
        assert!(by_type, "{member}");
    }
}

fn reference(url: &str) -> Value {
    json!({ "url": url, "mediaType": "application/pdf" })
}

#[test]
fn the_schema_and_the_type_agree_on_what_a_list_of_assurances_holds() {
    let key = "dueDiligenceAssurances";
    let (a, b) = (
        reference("https://example.com/a.pdf"),
        reference("https://example.com/b.pdf"),
    );
    let titled =
        json!({ "url": "https://example.com/a.pdf", "mediaType": "application/pdf", "title": "A" });
    let other_type = json!({ "url": "https://example.com/a.pdf", "mediaType": "text/html" });
    for (list, accepted) in [
        (json!(null), true),
        (json!([a.clone()]), true),
        (json!([a.clone(), b.clone()]), true),
        // Whole references are compared: the same link under another title or media type
        // is another reference to both.
        (json!([a.clone(), titled.clone()]), true),
        (json!([a.clone(), other_type]), true),
        (json!([a.clone(), a.clone()]), false),
        (json!([a.clone(), b.clone(), a.clone()]), false),
        (json!([titled.clone(), titled]), false),
        (json!([]), false),
        (json!([null]), false),
        (json!(["https://example.com/a.pdf"]), false),
        (json!([reference("ftp://example.com/a.pdf")]), false),
        (json!([reference("https:///a.pdf")]), false),
        (json!([{ "url": "https://example.com/a.pdf" }]), false),
        (json!({}), false),
    ] {
        let (by_schema, by_type) = judged(key, &list);
        assert_eq!(by_schema, accepted, "{list}");
        assert_eq!(by_type, accepted, "{list}");
        if !list.is_null() {
            let by_list = serde_json::from_value::<DocumentList>(list.clone()).is_ok();
            assert_eq!(by_list, accepted, "{list}");
        }
    }
}

/// The title of a reference in the list is text or absent, and a blank one is refused by
/// both. A stored `null` is read as absent by the type and refused by the schema here, which
/// is the safe direction, and is why `uniqueItems` can compare the members: a title that is
/// absent and one that is `null` could otherwise be told apart by the schema and not by the
/// type.
#[test]
fn a_title_in_the_list_is_text_or_absent() {
    let key = "dueDiligenceAssurances";
    let with = |title: Value| json!([{ "url": "https://example.com/a.pdf", "mediaType": "application/pdf", "title": title }]);
    for (title, accepted) in [
        (json!("Audit report"), true),
        (json!(""), false),
        (json!(" "), false),
        (json!(7), false),
        (json!(null), false),
    ] {
        let list = with(title.clone());
        let (by_schema, by_type) = judged(key, &list);
        assert_eq!(by_schema, accepted, "{title}");
        if title.is_null() {
            assert!(by_type, "{title}");
        } else {
            assert_eq!(by_type, accepted, "{title}");
        }
    }
    // The two duplicates the schema cannot tell apart are both refused or both read.
    let absent = json!({ "url": "https://example.com/a.pdf", "mediaType": "application/pdf" });
    let nulled = json!({ "url": "https://example.com/a.pdf", "mediaType": "application/pdf", "title": null });
    let (by_schema, by_type) = judged(key, &json!([absent, nulled]));
    assert!(!by_schema);
    assert!(!by_type);
}
