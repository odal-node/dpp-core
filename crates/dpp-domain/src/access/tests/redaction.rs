//! Path-aware, fail-closed redaction: nesting, arrays, key-name drift, and the
//! default that applies to a field no schema classified.

use std::collections::HashMap;

use serde_json::json;

use crate::test_support::{POINTS_2_AND_3, POINTS_2_AND_4};
use crate::{Disclosure, DisclosureSet};

use super::super::filter::filter_by_classes;
use super::super::policy::{ProductGroupAccessPolicy, name_for_rules};
use super::super::without_revealing_details;
use super::common::{battery_policy, filter_payload};

/// A policy classifying one **product-group** field — the scope a schema's
/// `x-disclosure` annotations live in. Tests using it put their data under
/// `productGroupData`, where such a class applies. The other fields they put there are public.
fn policy_with(name: &str, class: Disclosure) -> ProductGroupAccessPolicy {
    let mut field_disclosure: HashMap<String, Disclosure> = ["ok", "items", "public"]
        .map(|open| (open.to_owned(), Disclosure::Public))
        .into();
    field_disclosure.insert(name.to_owned(), class);
    ProductGroupAccessPolicy {
        name: "test".into(),
        product_group: "test".into(),
        field_disclosure,
        language_map_paths: Default::default(),
        envelope_disclosure: HashMap::new(),
        default_disclosure: Disclosure::Public,
        public_envelope_fields: Default::default(),
    }
}

/// A policy classifying one **envelope** field — the scope conformity evidence
/// and passport-level classes live in, which applies at any depth.
fn envelope_policy_with(name: &str, class: Disclosure) -> ProductGroupAccessPolicy {
    let mut envelope_disclosure = HashMap::new();
    envelope_disclosure.insert(name.to_owned(), class);
    ProductGroupAccessPolicy {
        name: "test".into(),
        product_group: "test".into(),
        field_disclosure: HashMap::new(),
        language_map_paths: Default::default(),
        envelope_disclosure,
        default_disclosure: Disclosure::Public,
        public_envelope_fields: Default::default(),
    }
}

/// A Confidential field nested inside an otherwise-public object must NOT leak.
#[test]
fn nested_confidential_field_is_redacted() {
    let policy = policy_with("jwsSignature", Disclosure::Conformity);
    let data = json!({
        "productGroupData": { "ok": 1, "jwsSignature": "leak-me" }
    });
    let decision = filter_by_classes(&data, &policy, DisclosureSet::PUBLIC);
    assert_eq!(decision.filtered_data["productGroupData"]["ok"], json!(1));
    assert!(
        decision.filtered_data["productGroupData"]
            .get("jwsSignature")
            .is_none(),
        "nested confidential field must be redacted, got {}",
        decision.filtered_data
    );
    assert!(
        decision
            .redacted_fields
            .contains(&"productGroupData.jwsSignature".to_owned())
    );
}

/// A confidential field inside an array of objects is redacted per element.
#[test]
fn confidential_field_in_array_is_redacted() {
    let policy = policy_with("secret", Disclosure::Conformity);
    let data = json!({
        "productGroupData": { "items": [ {"id": 1, "secret": "x"}, {"id": 2, "secret": "y"} ] }
    });
    let decision = filter_by_classes(&data, &policy, DisclosureSet::PUBLIC);
    for el in decision.filtered_data["productGroupData"]["items"]
        .as_array()
        .unwrap()
    {
        assert!(
            el.get("secret").is_none(),
            "array-nested secret must be redacted"
        );
        assert!(el.get("id").is_some());
    }
    assert!(
        decision
            .redacted_fields
            .contains(&"productGroupData.items[0].secret".to_owned())
    );
}

/// Casing/separator drift must not bypass redaction.
#[test]
fn casing_and_separator_drift_does_not_bypass() {
    let policy = policy_with("disassemblyInstructions", Disclosure::Restricted);
    let data = json!({ "disassembly_instructions": "secret", "public": 1 });
    let decision = filter_payload(&data, &policy, DisclosureSet::PUBLIC);
    assert!(
        decision
            .filtered_data
            .get("disassembly_instructions")
            .is_none(),
        "snake_case payload key must match camelCase policy key"
    );
    assert!(decision.filtered_data.get("public").is_some());
}

/// Fail-closed mode: with `default_disclosure = Confidential`, an unlisted field is redacted.
#[test]
fn fail_closed_default_disclosure_redacts_unlisted() {
    let mut policy = envelope_policy_with("publicField", Disclosure::Public);
    policy.default_disclosure = Disclosure::Conformity;
    let data = json!({ "publicField": "ok", "unclassified": "should-not-leak" });
    let decision = filter_by_classes(&data, &policy, DisclosureSet::PUBLIC);
    assert_eq!(decision.filtered_data["publicField"], json!("ok"));
    assert!(
        decision.filtered_data.get("unclassified").is_none(),
        "fail-closed: unlisted field must be redacted"
    );
}

/// Locks the current-correct Public view of a passport carrying both a nested
/// `facility` snapshot and a `manufacturer`: under the default passport policy,
/// Annex III facility + operator identity stay public (no requirement to redact).
#[test]
fn passport_default_keeps_facility_and_manufacturer_public() {
    let policy = ProductGroupAccessPolicy::passport_default();
    let data = json!({
        "id": "x",
        "manufacturer": { "name": "Example Batteries GmbH", "address": "Berlin, DE" },
        "facility": { "scheme": "gln", "value": "4012345000009",
                      "name": "Default Plant", "country": "DE", "address": "1 Allee, Berlin" },
        "operatorIdentifier": "DE123456789"
    });
    let out = filter_by_classes(&data, &policy, DisclosureSet::PUBLIC).filtered_data;
    assert_eq!(out["facility"]["value"], json!("4012345000009"));
    assert_eq!(out["facility"]["address"], json!("1 Allee, Berlin"));
    assert_eq!(out["manufacturer"]["address"], json!("Berlin, DE"));
    assert_eq!(out["operatorIdentifier"], json!("DE123456789"));
}

/// Documents what remains of the leaf-key collision, and where it now stops.
///
/// **Still true, within one scope:** elevating a *generic* leaf name redacts it
/// in every object it appears in at that scope. Gating `address` drops both
/// `facility.address` and `manufacturer.address`, because matching is by leaf
/// name and neither is more specific than the other. Policies must therefore
/// still use specific field names.
///
/// **No longer true across scopes:** a class drawn from a *product group's*
/// schema no longer reaches the envelope. It used to, and that was the defect —
/// a schema describes the contents of `productGroupData` and has no authority
/// over the passport around it, so a product group declaring `address`,
/// `recordedAt` or `name` could silently reclassify an envelope field of the
/// same name. Both halves are asserted below; dropping either loses a real
/// property.
#[test]
fn generic_leaf_key_collides_within_a_scope_but_not_across_them() {
    let data = json!({
        "manufacturer": { "name": "ACME", "address": "Berlin, DE" },
        "facility": { "value": "4012345000009", "address": "1 Allee, Berlin" },
        "productGroupData": { "supplier": { "address": "Rue X, Paris" } }
    });

    // Envelope-scoped class: collides across envelope objects, as before.
    let mut envelope = ProductGroupAccessPolicy::passport_default();
    envelope
        .envelope_disclosure
        .insert("address".into(), Disclosure::Restricted);
    let out = filter_by_classes(&data, &envelope, DisclosureSet::PUBLIC).filtered_data;
    assert!(
        out["manufacturer"].get("address").is_none(),
        "collision: gating `address` also drops manufacturer.address"
    );
    assert!(
        out["facility"].get("address").is_none(),
        "collision: gating `address` also drops facility.address"
    );
    // Non-colliding leaves are untouched.
    assert_eq!(out["facility"]["value"], json!("4012345000009"));

    // Product-group-scoped class: reaches its own payload and nothing else.
    let product_group = policy_with("address", Disclosure::Restricted);
    let out = filter_by_classes(&data, &product_group, DisclosureSet::PUBLIC).filtered_data;
    assert!(
        out["productGroupData"]["supplier"].get("address").is_none(),
        "a product group's class must apply inside its own payload"
    );
    assert_eq!(
        out["manufacturer"]["address"],
        json!("Berlin, DE"),
        "a product group's schema has no authority over the envelope"
    );
    assert_eq!(out["facility"]["address"], json!("1 Allee, Berlin"));
}

/// A field that nobody classified is shown to nobody, and a note about it goes with it. One below
/// a public field goes where that field goes.
#[test]
fn a_field_nobody_classified_is_in_no_view() {
    let policy = battery_policy();
    let document = json!({
        "productName": "Cell",
        "somethingNew": "in the envelope",
        "productGroupData": {
            "productGroup": "battery",
            "batteryChemistry": "LFP",
            "unknown": "secret",
            "manufacturingPlace": { "unknown": "Leipzig" },
        },
        "personalData": {
            "unknown": { "held": "outside", "record": "rec-1" },
            "unknown.name": { "held": "outside", "record": "rec-2" },
            "absent": { "held": "nothing" },
        },
        "complianceResult": { "warnings": [
            { "code": "a", "field": "/unknown", "message": "secret" },
            { "code": "b", "field": "/productGroupData/unknown", "message": "secret" },
            { "code": "c", "field": "/batteryChemistry", "message": "" },
            { "code": "d", "field": "/manufacturer/website", "message": "" },
        ]},
    });
    let mut expected = document.clone();
    let data = expected["productGroupData"].as_object_mut().expect("data");
    data.remove("unknown");
    // Nothing is said about a field that is not there, so a finished view keeps what it has.
    expected["personalData"] = json!({ "absent": { "held": "nothing" } });
    let notes = expected["complianceResult"]["warnings"].as_array_mut();
    notes.expect("notes").drain(..2);

    for classes in [DisclosureSet::PUBLIC, POINTS_2_AND_4, POINTS_2_AND_3] {
        let decision = filter_by_classes(&document, &policy, classes);
        assert_eq!(decision.filtered_data, expected, "{classes:?}");
        assert_eq!(decision.redacted_fields, ["productGroupData.unknown"]);
        let payload = filter_payload(&document["productGroupData"], &policy, classes);
        assert_eq!(payload.filtered_data, expected["productGroupData"]);
        // What is left out once is not missed the second time, so a signature still fits.
        let again = filter_by_classes(&expected, &policy, classes);
        assert_eq!(again.filtered_data, expected);
        assert!(again.redacted_fields.is_empty());
    }
    assert_eq!(without_revealing_details(&document, &policy), expected);

    // Without a schema nobody can say which fields are known.
    let no_schema = ProductGroupAccessPolicy::passport_default();
    let view = filter_by_classes(&document, &no_schema, POINTS_2_AND_4);
    assert_eq!(view.filtered_data, document);
}

/// A key can hold a dot itself. What is said about it goes with it, whether nobody classified it
/// or a rule names it, and what is said about its neighbours stays.
#[test]
fn what_is_said_about_a_key_with_a_dot_goes_with_it() {
    let schema = json!({ "properties": {
        "serialNumber": { "x-disclosure": "restricted" },
        "supplier": { "x-disclosure": "public" },
    }});
    let policy =
        ProductGroupAccessPolicy::from_schema("x", "1.0.0", &schema.to_string()).expect("a policy");
    let statement = json!({ "held": "nothing" });
    let note = |field: &str| json!({ "code": "a", "field": field, "message": "secret" });
    let document = |fields: &[&str], notes: &[&str], data: serde_json::Value| {
        let about = fields.iter().map(|f| ((*f).to_owned(), statement.clone()));
        json!({
            "productGroupData": data,
            "personalData": about.collect::<serde_json::Map<_, _>>(),
            "complianceResult": {
                "warnings": notes.iter().map(|field| note(field)).collect::<Vec<_>>(),
            },
        })
    };
    let kept = ["supplier", "supplier.name", "unknownish", "absent.name"];
    let whole = document(
        &[
            &kept[..],
            &["unknown.name", "unknown.name.first", "serial.number"],
        ]
        .concat(),
        &[
            &kept[..],
            &[
                "/unknown.name",
                "/productGroupData/unknown.name",
                "unknown.name",
                "/unknown.name/first",
            ],
            &["/serial.number", "serial.number"],
        ]
        .concat(),
        json!({ "supplier": { "name": "s" }, "unknown.name": { "first": "secret" }, "serial.number": "secret" }),
    );
    let view = document(&kept, &kept, json!({ "supplier": { "name": "s" } }));

    let public = filter_by_classes(&whole, &policy, DisclosureSet::PUBLIC).filtered_data;
    assert_eq!(public, view);
    // A finished view stays as it was signed.
    let again = filter_by_classes(&view, &policy, DisclosureSet::PUBLIC).filtered_data;
    assert_eq!(again, view);

    // The text for every reader keeps a classified field, and so what is stated about it.
    let text = without_revealing_details(&whole, &policy);
    let mut stated = view["personalData"].clone();
    stated["serial.number"] = statement.clone();
    assert_eq!(text["personalData"], stated);
    assert_eq!(text["complianceResult"], view["complianceResult"]);
}

/// One long name above many hidden fields would be repeated in the report for each of them, and
/// one made of signs compared again for each of them and every rule, which takes minutes here.
#[test]
fn a_hostile_name_costs_neither_time_nor_memory() {
    let policy = policy_with("secret", Disclosure::Restricted);
    let items = vec![json!({ "secret": 0 }); 40_000];
    let document = json!({ "ok": { "-".repeat(100_000): items } });
    let decision = filter_payload(&document, &policy, DisclosureSet::PUBLIC);

    let reported: usize = decision.redacted_fields.iter().map(String::len).sum();
    assert!((900_000..=1 << 20).contains(&reported), "{reported}");
    // Nothing is shown because it was not reported.
    assert!(!decision.filtered_data.to_string().contains("secret"));
}

/// Nor do thousands of keys with a dot beside as many paths, or one path of nothing but dots. Every
/// path held against every key takes longer here than all other tests of this module.
#[test]
fn hostile_paths_are_not_held_against_every_key() {
    let policy = policy_with("secret", Disclosure::Restricted);
    let dots = ".".repeat(100_000);
    let many = |name: &str| -> Vec<String> { (0..10_000).map(|n| format!("{name}.{n}")).collect() };
    let data = many("a").into_iter().chain([dots.clone()]);
    let fields: Vec<_> = [many("b"), vec![format!("{dots}.b")]].concat();
    let document = json!({
        "productGroupData": data.map(|key| (key, json!(0))).collect::<serde_json::Map<_, _>>(),
        "personalData": fields.iter().map(|f| (f.clone(), json!({}))).collect::<serde_json::Map<_, _>>(),
        "complianceResult": {
            "warnings": fields.iter().map(|field| json!({ "field": format!("/{field}") })).collect::<Vec<_>>(),
        },
    });
    let view = filter_by_classes(&document, &policy, DisclosureSet::PUBLIC).filtered_data;
    let text = without_revealing_details(&document, &policy);
    for kept in [&view, &text] {
        // What is said about a member that is not there stays, and the member of dots is left out.
        assert_eq!(kept["productGroupData"], json!({}));
        assert_eq!(
            kept["personalData"].as_object().map(|s| s.len()),
            Some(10_000)
        );
        assert_eq!(
            kept["complianceResult"]["warnings"]
                .as_array()
                .map(Vec::len),
            Some(10_000)
        );
    }
}

/// What does not count in a name is skipped once, and not again for every rule and every field
/// below it.
#[test]
fn a_name_made_of_signs_is_compared_once() {
    let signs = "-".repeat(200);
    let policy = battery_policy();
    for name in [
        format!("{signs}batteryStatus"),
        format!("battery{signs}status"),
        format!("BATTERY_{signs}_STATUS"),
    ] {
        let decision = filter_payload(
            &json!({ name.clone(): "re-used" }),
            &policy,
            DisclosureSet::PUBLIC,
        );
        assert_eq!(
            decision.filtered_data,
            json!({}),
            "a drift in the spelling hides nothing"
        );
        assert_eq!(name_for_rules(&name).to_lowercase(), "-batterystatus");
    }
    assert_eq!(name_for_rules("battery-status"), "battery-status");

    // A long name is not taken for one that has to be written exactly.
    for name in ["productGroup".to_owned(), format!("{signs}productGroup")] {
        let shown = filter_payload(&json!({ name.clone(): "x" }), &policy, POINTS_2_AND_3);
        let is_the_tag = name == "productGroup";
        assert_eq!(shown.filtered_data.get(&name).is_some(), is_the_tag);
    }
}

/// A class on something inside a field says nothing about the field itself.
#[test]
fn a_field_is_not_classified_by_what_is_in_it() {
    let read = |field: serde_json::Value| {
        let schema = json!({ "properties": { "supplier": field } });
        ProductGroupAccessPolicy::from_schema("x", "1.0.0", &schema.to_string()).expect("a policy")
    };
    // Also when something in it has the same name.
    let inner = json!({
        "name": { "x-disclosure": "restricted" },
        "supplier": { "x-disclosure": "public" },
        "code": {},
    });
    let document = json!({ "supplier": { "name": "hidden", "code": "unclassified" } });
    let seen = |policy| filter_payload(&document, &policy, DisclosureSet::PUBLIC).filtered_data;

    assert_eq!(seen(read(json!({ "properties": inner }))), json!({}));
    assert_eq!(
        seen(read(
            json!({ "x-disclosure": "public", "properties": inner })
        )),
        json!({ "supplier": { "code": "unclassified" } })
    );
}
