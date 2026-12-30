//! What a view says about the product data through `complianceResult` and `lintResult`: nothing
//! about a field its reader may not see.

use serde_json::{Value, json};

use crate::access::{
    ProductGroupAccessPolicy, filter_by_audience, redact_passport, without_revealing_details,
};
use crate::compliance::{ComplianceFinding, ComplianceResult};
use crate::disclosure::Audience;
use crate::passport::{PASSPORT_PROOF_FIELDS, Passport};
use crate::plausibility::{LintFinding, LintResult, LintSeverity};
use crate::product_group::{BatteryStatus, ProductGroup, ProductGroupData};

const VERSION: &str = "2.12.0";
const AUDIENCES: [Audience; 3] = [
    Audience::Public,
    Audience::LegitimateInterest,
    Audience::Authority,
];

/// A second-life battery with a note about its hidden status, one about a public field and one
/// about no single field.
fn passport() -> Passport {
    let mut battery = crate::test_support::sample_battery_data();
    battery.battery_status = Some(BatteryStatus::ReUsed);
    let mut passport = Passport {
        product_group: ProductGroup::Battery,
        product_group_data: Some(ProductGroupData::Battery(Box::new(battery))),
        schema_version: VERSION.into(),
        ..crate::test_support::sample_passport()
    };
    let note = |code: &str, field: &str| ComplianceFinding::new(code, field, code);
    let determination = ComplianceResult {
        violations: vec![note("hidden", "/productGroupData/batteryStatus")],
        warnings: vec![
            note("hidden", "/batteryStatus"),
            note("shown", "/batteryChemistry"),
            note("shown", ""),
        ],
        receipt: Some(json!({"inputHash": "receipt-hash", "rulesetId": "r"})),
        ..ComplianceResult::passthrough()
    };
    passport
        .attach_compliance_result(determination)
        .expect("bound");
    let finding = |field: &str| LintFinding {
        code: "lint".into(),
        field: field.into(),
        severity: LintSeverity::Notice,
        message: String::new(),
    };
    passport.lint_result = Some(LintResult {
        pack_version: "test".into(),
        findings: vec![finding("batteryStatus"), finding("batteryChemistry")],
        assessed_at: chrono::Utc::now(),
    });
    passport
}

fn policy() -> ProductGroupAccessPolicy {
    ProductGroupAccessPolicy::for_passport("battery", VERSION).expect("a policy")
}

fn codes(view: &Value, list: &str) -> Vec<String> {
    let notes = view["complianceResult"][list].as_array();
    let notes = notes.into_iter().flatten();
    notes
        .map(|note| note["code"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn lint_fields(view: &Value) -> usize {
    view["lintResult"]["findings"]
        .as_array()
        .map_or(0, Vec::len)
}

/// Whoever holds the rest of the data could check a guess about a hidden field against it, and
/// an authority does not see the data of a single battery either.
#[test]
fn no_view_carries_the_hash_over_the_product_data() {
    let passport = passport();
    assert!(
        serde_json::to_value(&passport).expect("JSON")["complianceResult"]["inputHash"].is_string()
    );
    for audience in AUDIENCES {
        let result = &redact_passport(&passport, audience).0["complianceResult"];
        assert!(result.get("inputHash").is_none(), "{audience:?}");
        assert!(result["complianceStatus"].is_string(), "{audience:?}");
        let audits = audience == Audience::Authority;
        assert_eq!(
            result["receipt"].get("inputHash").is_some(),
            audits,
            "{audience:?}"
        );
        assert_eq!(result["receipt"]["rulesetId"], "r");
    }
}

/// Also when nothing is hidden: a hash that is missing only then would say so.
#[test]
fn the_hash_is_left_out_of_a_view_that_hides_nothing_too() {
    let data = json!({
        "productGroup": "steel",
        "productIdentifier": {"scheme": "gs1", "gtin": "09506000134352"},
        "productCategory": "flat",
        "productionRoute": "blast-furnace",
        "countryOfOrigin": "DE",
        "co2ePerTonneSteel": 1.8,
        "recycledScrapContentPct": 20.0,
    });
    let mut passport = Passport {
        product_group: ProductGroup::Steel,
        product_group_data: Some(serde_json::from_value(data).expect("steel data")),
        schema_version: crate::test_support::current_schema_version("steel"),
        ..crate::test_support::sample_passport()
    };
    passport
        .attach_compliance_result(ComplianceResult::passthrough())
        .expect("bound");
    let view = redact_passport(&passport, Audience::Public).0;
    assert!(view["complianceResult"].get("inputHash").is_none());
}

#[test]
fn a_note_goes_where_its_field_goes() {
    let passport = passport();
    for (audience, sees_status) in [
        (Audience::Public, false),
        (Audience::LegitimateInterest, true),
        (Audience::Authority, false),
    ] {
        let view = redact_passport(&passport, audience).0;
        let seen = view["productGroupData"].get("batteryStatus").is_some();
        assert_eq!(seen, sees_status, "the premise, {audience:?}");
        let mut expected = vec!["shown", "shown"];
        if sees_status {
            expected.insert(0, "hidden");
        }
        assert_eq!(codes(&view, "warnings"), expected, "{audience:?}");
        // Not an empty list, which would say that something was taken out.
        let violations = view["complianceResult"].get("violations");
        assert_eq!(violations.is_some(), sees_status, "{audience:?}");
        assert!(view.get("lintResult").is_none(), "{audience:?}");
    }
}

/// Without a policy nobody can say who may see a field.
#[test]
fn a_view_without_a_policy_keeps_only_notes_about_no_field() {
    let mut passport = passport();
    passport.schema_version = "99.0.0".into();
    for audience in AUDIENCES {
        let view = redact_passport(&passport, audience).0;
        assert_eq!(codes(&view, "warnings"), ["shown"], "{audience:?}");
        assert!(view["complianceResult"].get("inputHash").is_none());
    }
}

/// A host that drives the filter over a whole passport is not given away either. The hash stays
/// for a reader who sees everything it covers: here a legitimate interest, from whom the filter
/// withholds no product data. The note of a lint goes where its field goes, for a view that was
/// signed while `lintResult` was still part of one.
#[test]
fn the_filter_takes_out_what_gives_away_the_fields_it_hides() {
    let document = serde_json::to_value(passport()).expect("JSON");
    for audience in AUDIENCES {
        let view = filter_by_audience(&document, &policy(), audience).filtered_data;
        let sees_all = view["productGroupData"] == document["productGroupData"];
        assert_eq!(sees_all, audience == Audience::LegitimateInterest);
        let findings = match audience {
            Audience::Public => 0,
            Audience::LegitimateInterest => 2,
            Audience::Authority => 1,
        };
        assert_eq!(lint_fields(&view), findings, "{audience:?}");
        let hash = view["complianceResult"].get("inputHash");
        assert_eq!(hash.is_some(), sees_all, "{audience:?}");
        let shown = codes(&view, "warnings");
        assert_eq!(
            shown.contains(&"hidden".to_owned()),
            sees_all,
            "{audience:?}"
        );
    }
}

/// A view published before the hash and the notes were taken out is signed as it is, and a
/// reader that filters it again must get the bytes the signature covers.
#[test]
fn filtering_a_signed_view_again_changes_nothing() {
    let document = serde_json::to_value(passport()).expect("JSON");
    for audience in AUDIENCES {
        let mut signed = redact_passport(&passport(), audience).0;
        signed["complianceResult"] = document["complianceResult"].clone();
        let again = filter_by_audience(&signed, &policy(), audience).filtered_data;
        assert_eq!(again, signed, "{audience:?}");
    }
}

/// One text for every reader keeps a note only where all who see it may see its field, and no
/// signature, because each contains the passport it was made over.
#[test]
fn a_text_for_every_reader_keeps_what_each_of_them_may_know() {
    let mut document = serde_json::to_value(passport()).expect("JSON");
    for proof in PASSPORT_PROOF_FIELDS {
        document[*proof] = json!("signed");
    }
    let kept = without_revealing_details(&document, &policy());
    for proof in PASSPORT_PROOF_FIELDS {
        assert!(kept.get(*proof).is_none(), "{proof}");
    }
    assert!(kept["complianceResult"].get("inputHash").is_none());
    assert!(
        kept["complianceResult"]["receipt"]
            .get("inputHash")
            .is_none()
    );
    assert_eq!(codes(&kept, "warnings"), ["shown", "shown"]);
    assert!(kept.get("lintResult").is_none());
    assert_eq!(kept["productGroupData"], document["productGroupData"]);
}

/// A note may point into a list, and a pointer may escape a name.
#[test]
fn a_note_about_one_element_of_a_hidden_list_is_hidden() {
    let mut document = json!({
        "productGroupData": {"cathodeMaterial": [{"name": "LFP"}]},
        "complianceResult": {"warnings": [
            {"code": "hidden", "field": "/cathodeMaterial/0/name", "message": ""},
            {"code": "hidden", "field": "cathode_material", "message": ""},
            {"code": "shown", "field": "/unknown~1name", "message": ""},
            {"code": "shown", "message": ""},
        ]},
    });
    let view = filter_by_audience(&document, &policy(), Audience::Public).filtered_data;
    assert_eq!(codes(&view, "warnings"), ["shown", "shown"]);
    // Without the list there is nothing to give away.
    document["productGroupData"] = json!({});
    let view = filter_by_audience(&document, &policy(), Audience::Public).filtered_data;
    assert_eq!(codes(&view, "warnings").len(), 4);
}

/// The languages of a text are no fields, although `se-AL` spells `seal`, which only an authority
/// may see. A note about one goes where the text goes, and a signed view keeps it.
#[test]
fn a_note_about_one_language_of_a_visible_text_stays() {
    let mut document = json!({
        "productGroupData": {"batteryStatus": "re-used", "extinguishingAgent": {"se-AL": "Sand"}},
        "complianceResult": {"warnings": [
            {"code": "shown", "field": "/productGroupData/extinguishingAgent/se-AL", "message": ""},
            {"code": "hidden", "field": "/batteryStatus", "message": ""},
        ]},
    });
    let view = filter_by_audience(&document, &policy(), Audience::Public).filtered_data;
    assert_eq!(codes(&view, "warnings"), ["shown"]);
    assert_eq!(
        codes(&without_revealing_details(&document, &policy()), "warnings"),
        ["shown"]
    );

    let mut typed = passport();
    let Some(ProductGroupData::Battery(battery)) = &mut typed.product_group_data else {
        panic!("a battery");
    };
    battery.extinguishing_agent =
        Some(serde_json::from_value(json!({"se-AL": "Sand"})).expect("a text"));
    let field = "/extinguishingAgent/se-AL";
    typed.compliance_result.as_mut().expect("a result").warnings =
        vec![ComplianceFinding::new("shown", field, "")];
    let view = redact_passport(&typed, Audience::Public).0;
    assert_eq!(codes(&view, "warnings"), ["shown"]);

    // A finished view, with a note that was published before this rule.
    document["productGroupData"] = json!({"extinguishingAgent": {"se-AL": "Sand"}});
    let again = filter_by_audience(&document, &policy(), Audience::Public).filtered_data;
    assert_eq!(again, document);
}

/// A property may be called by a number. A note about it is not one about a place in a list, and
/// not one about no field.
#[test]
fn a_note_about_a_hidden_property_named_by_a_number_is_hidden() {
    let schema = json!({"type": "object", "properties": {
        "0": {"type": "string", "x-disclosure": "restricted"},
        "parts": {"type": "object", "x-disclosure": "public", "properties": {
            "1": {"type": "string", "x-disclosure": "restricted"},
        }},
    }});
    let policy = ProductGroupAccessPolicy::from_schema("custom", "1.0.0", &schema.to_string())
        .expect("a policy");
    let note = |field: &str| json!({"code": field, "field": field, "message": "secret"});
    let mut document = json!({
        "productGroupData": {"0": "secret", "parts": {"1": "secret"}},
        "complianceResult": {"warnings": [note("/0"), note("/productGroupData/0"), note("/parts/1"), note("")]},
    });
    for kept in [
        filter_by_audience(&document, &policy, Audience::Public).filtered_data,
        without_revealing_details(&document, &policy),
    ] {
        assert_eq!(codes(&kept, "warnings"), [""]);
    }
    // Also when only one of them is stated, so that nothing says what the other number is.
    document["productGroupData"] = json!({"0": "secret"});
    let view = filter_by_audience(&document, &policy, Audience::Public).filtered_data;
    assert_eq!(codes(&view, "warnings"), [""]);
}

/// A property may also have an empty name, and `/` is the pointer to it. Only a note without a
/// `field`, or with an empty one, is about no field.
#[test]
fn a_note_about_a_hidden_property_with_an_empty_name_is_hidden() {
    let hidden = json!({"type": "string", "x-disclosure": "restricted"});
    let schema = json!({"type": "object", "properties": {
        "": hidden,
        "parts": {"type": "object", "x-disclosure": "public", "properties": {"": hidden}},
    }});
    let policy = ProductGroupAccessPolicy::from_schema("custom", "1.0.0", &schema.to_string())
        .expect("a policy");
    let note = |field: &str| json!({"code": field, "field": field, "message": "secret"});
    let document = json!({
        "productGroupData": {"": "secret", "parts": {"": "secret"}},
        "complianceResult": {"warnings": [
            note("/"), note("/productGroupData/"), note("/parts/"), note("/productGroupData/parts/"),
            note("/parts"), note("/productGroupData"), note(""), {"code": "none", "message": ""},
        ]},
    });
    let view = filter_by_audience(&document, &policy, Audience::Public).filtered_data;
    assert_eq!(
        view["productGroupData"],
        json!({"parts": {}}),
        "the premise"
    );
    for kept in [view, without_revealing_details(&document, &policy)] {
        assert_eq!(
            codes(&kept, "warnings"),
            ["/parts", "/productGroupData", "", "none"]
        );
    }
}
