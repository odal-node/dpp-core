//! Deriving a policy from a schema: unusable input, unrecognised tokens, nested
//! annotations, and what a version bump moves.

use serde_json::json;

use crate::{Audience, Disclosure, ProductGroupCatalog};

use super::super::super::policy::{DocumentScope, ProductGroupAccessPolicy};
use super::super::common::{battery_policy, filter_payload};

/// The schema-sourced policy agrees with the catalog's own disclosure map.
///
/// The catalog keeps its disclosure map per product group, and other checks read
/// that map directly. A divergence from a schema version's annotations would leave
/// two sources disagreeing about the same field's class.
#[test]
fn the_schema_policy_matches_the_catalog_map_today() {
    let reg = crate::schemas::VersionedSchemaRegistry::new();
    let (version, json) = reg.latest("battery").expect("battery schema exists");
    let from_schema = ProductGroupAccessPolicy::from_schema("battery", &version.to_string(), json)
        .expect("the current schema yields a policy");
    let catalog = ProductGroupCatalog::new();
    let catalog_map = &catalog.get("battery").expect("in catalog").disclosure;

    for (field, class) in catalog_map {
        assert_eq!(
            from_schema.disclosure_for_field(field),
            *class,
            "'{field}' disagrees between the catalog map and the schema annotation"
        );
    }
}

/// A schema with no `properties` yields no policy rather than an all-public one.
///
/// Failing open here would serve every field of an unparseable product group to
/// anyone, which is the fail-open class this project already fixed once at the
/// unknown-product group boundary.
#[test]
fn an_unusable_schema_yields_no_policy() {
    assert!(ProductGroupAccessPolicy::from_schema("battery", "9.9.9", "not json").is_none());
    assert!(
        ProductGroupAccessPolicy::from_schema("battery", "9.9.9", r#"{"type":"object"}"#).is_none()
    );
}

/// A class nobody can read refuses the schema. Read past, one transposed character would publish
/// a field that was meant to be withheld, and nothing that uses the policy would notice.
///
/// Raising the default instead does not work: the policy is applied to the whole document, and
/// the envelope's public fields are declared in no product group schema, so a non-public default
/// would erase them.
#[test]
fn a_class_that_cannot_be_read_refuses_the_schema() {
    for class in [
        json!("restrcted"),
        json!("Restricted"),
        json!(""),
        json!(null),
        json!(["restricted"]),
    ] {
        let property = json!({ "type": "string", "x-disclosure": class });
        for schema in [
            json!({ "properties": { "supplier": property } }),
            json!({ "properties": { "supplier": { "type": "array", "items": property } } }),
            json!({ "properties": { "supplier": { "properties": { "name": property } } } }),
            json!({ "properties": {}, "definitions": { "party": property } }),
        ] {
            let read = ProductGroupAccessPolicy::from_schema("x", "1.0.0", &schema.to_string());
            assert!(read.is_none(), "{schema}");
        }
    }
}

/// A class counts wherever a schema can write it for one position.
#[test]
fn a_class_beside_the_property_counts_as_one_on_it() {
    let hidden = json!({ "type": "string", "x-disclosure": "restricted" });
    let party = json!({ "party": hidden });
    for schema in [
        json!({ "properties": { "supplier": hidden } }),
        json!({ "properties": { "supplier": { "$ref": "#/definitions/party" } }, "definitions": party }),
        json!({ "properties": { "supplier": { "$ref": "#/$defs/party" } }, "$defs": party }),
        json!({ "properties": { "supplier": { "allOf": [hidden] } } }),
        json!({ "properties": { "supplier": { "oneOf": [hidden, { "type": "null" }] } } }),
        json!({ "properties": { "supplier": { "if": {}, "then": hidden } } }),
        json!({ "properties": { "supplier": { "type": "array", "items": hidden } } }),
        // The stricter of two holds.
        json!({ "properties": { "supplier": { "x-disclosure": "public", "allOf": [hidden] } } }),
    ] {
        let policy = ProductGroupAccessPolicy::from_schema("x", "1.0.0", &schema.to_string())
            .unwrap_or_else(|| panic!("refused: {schema}"));
        assert_eq!(
            policy.disclosure_for_field("supplier"),
            Disclosure::Restricted,
            "{schema}"
        );
    }
}

/// A class with no key to go by could never be applied.
#[test]
fn a_class_that_names_no_field_refuses_the_schema() {
    let hidden = json!({ "type": "string", "x-disclosure": "restricted" });
    let by_ref = json!({ "$ref": "#/definitions/party" });
    let with = |mut schema: serde_json::Value| {
        schema["definitions"] = json!({ "party": hidden });
        schema
    };
    for schema in [
        json!({ "x-disclosure": "restricted", "properties": {} }),
        json!({ "properties": { "extra": { "additionalProperties": hidden } } }),
        with(json!({ "properties": { "extra": { "additionalProperties": by_ref } } })),
        with(json!({ "properties": { "extra": { "patternProperties": { "^x": by_ref } } } })),
        with(json!({ "properties": { "extra": { "items": [by_ref] } } })),
    ] {
        let read = ProductGroupAccessPolicy::from_schema("x", "1.0.0", &schema.to_string());
        assert!(read.is_none(), "{schema}");
    }
}

/// A nested property's declared class is read, and it is enforced.
///
/// The regression this pins: `from_schema` read `schema["properties"]` and
/// stopped, while `filter_by_audience` classifies keys at every depth. A
/// property annotated `restricted` inside an object was not in the map at all,
/// so it fell to `default_disclosure` — `Public` — and was served to anyone.
///
/// The shape of that failure is what makes it worth a test of its own: the
/// author did everything right. The annotation sat in the place the
/// constructor's own doc comment says to put it, and it did nothing. Neither
/// build-time gate looked deep enough to say so.
#[test]
fn a_nested_property_is_classified_by_its_own_annotation() {
    let schema = r#"{
        "properties": {
            "supplier": {
                "type": "object",
                "x-disclosure": "public",
                "properties": {
                    "tradingName":     { "type": "string", "x-disclosure": "public" },
                    "internalContact": { "type": "string", "x-disclosure": "restricted" }
                }
            },
            "shipments": {
                "type": "array",
                "x-disclosure": "public",
                "items": {
                    "type": "object",
                    "properties": {
                        "reference":  { "type": "string", "x-disclosure": "public" },
                        "unitCostEur": { "type": "number", "x-disclosure": "conformity" }
                    }
                }
            }
        }
    }"#;
    let policy =
        ProductGroupAccessPolicy::from_schema("battery", "9.9.9", schema).expect("has properties");

    assert_eq!(
        policy.disclosure_for_field("internalContact"),
        Disclosure::Restricted,
        "a nested annotation must reach the policy map"
    );
    assert_eq!(
        policy.disclosure_for_field("unitCostEur"),
        Disclosure::Conformity,
        "inside array items, too"
    );

    // And through the filter, which is where it actually mattered.
    let data = json!({
        "supplier":  { "tradingName": "ACME", "internalContact": "ops@example.invalid" },
        "shipments": [ { "reference": "S-1", "unitCostEur": 12.5 } ]
    });
    let public = filter_payload(&data, &policy, Audience::Public).filtered_data;

    assert!(
        public["supplier"].get("internalContact").is_none(),
        "the public view must not carry a nested restricted field"
    );
    assert_eq!(
        public["supplier"]["tradingName"],
        json!("ACME"),
        "its public sibling survives"
    );
    assert!(
        public["shipments"][0].get("unitCostEur").is_none(),
        "conformity content inside an array item is withheld from the public"
    );
    assert_eq!(public["shipments"][0]["reference"], json!("S-1"));

    // The audience that may see it, does.
    let authority = filter_payload(&data, &policy, Audience::Authority).filtered_data;
    assert_eq!(authority["shipments"][0]["unitCostEur"], json!(12.5));
    assert_eq!(
        authority["supplier"]["internalContact"],
        json!("ops@example.invalid")
    );
}

/// Two normalized-equal keys give one answer, and the same answer every time.
///
/// `field_disclosure` is keyed by literal name but matched after
/// normalization, so `jwsSignature` and `jws_signature` both answer one lookup.
/// Resolving by `HashMap` iteration order meant resolving by an unspecified,
/// per-map-reseeded order: the same policy could answer `Conformity` once and
/// `Public` the next call, in one process.
///
/// Built fresh inside the loop on purpose — `RandomState` seeds per map, so a
/// single map reused across iterations would report a stable answer and prove
/// nothing.
#[test]
fn an_ambiguous_field_name_resolves_the_same_way_every_time() {
    // A `HashSet`, not a `BTreeSet`: `Disclosure` is a lattice and deliberately
    // implements no `Ord`, because ordering it is exactly the mistake
    // `Audience`'s doc comment exists to prevent.
    let mut answers = std::collections::HashSet::new();
    for _ in 0..512 {
        let mut policy = ProductGroupAccessPolicy::passport_default();
        policy
            .field_disclosure
            .insert("jws_signature".into(), Disclosure::Public);
        answers.insert(policy.disclosure_for_field("jwsSignature"));
    }
    assert_eq!(
        answers.len(),
        1,
        "one lookup must not depend on hash order; got {answers:?}"
    );
    assert!(
        answers.contains(&Disclosure::Conformity),
        "and ambiguity must resolve to the more restrictive class; got {answers:?}"
    );
}

/// The version axis is live: two versions of one product group yield different maps.
///
/// Without this, `for_schema_version` could be reading the current version for
/// every input and nothing would notice — every version currently carries
/// identical *classes*, so class comparison cannot tell the two apart. The
/// field **set** can: `dueDiligenceUrl` arrived in battery v2.0.0, so v1.0.0
/// must not classify it.
///
/// A field the declared version does not know is not thereby restricted — it
/// falls to the public default, which is exactly why `dpp-aas` carries a
/// structural backstop that drops `productGroupData` keys the version does not
/// declare. Both halves are asserted here so the pair cannot drift apart.
#[test]
fn an_older_version_classifies_only_the_fields_it_declared() {
    let old = ProductGroupAccessPolicy::for_schema_version("battery", "1.0.0")
        .expect("v1.0.0 is a registered battery version");
    let current = battery_policy();

    assert!(
        !old.field_disclosure.contains_key("dueDiligenceUrl"),
        "v1.0.0 predates the field and must not classify it"
    );
    assert!(
        current.field_disclosure.contains_key("dueDiligenceUrl"),
        "the current version does classify it"
    );
    assert!(
        old.field_disclosure.len() < current.field_disclosure.len(),
        "v1.0.0 declares strictly fewer fields, so the two policies are not the same object"
    );
    // The consequence the backstop exists for.
    assert_eq!(
        old.disclosure_for_field("dueDiligenceUrl"),
        Disclosure::Public,
        "an undeclared field falls to the public default rather than being withheld"
    );
}

/// Why disclosure is sourced from the passport's own schema version.
///
/// This began as a record of a live defect: the class map had no version axis,
/// so it was read from the compiled-in catalog at *serve* time while passport
/// signatures were frozen at publish and keyed by disclosure set. A delegated
/// act reclassifying one field — `restricted → public` is the move these acts
/// make — would have changed the public bytes served for an already-published
/// passport, breaking verification for every affected passport at once with
/// nothing to detect it.
///
/// That is fixed: `ProductGroupAccessPolicy::for_schema_version` reads the classes
/// from the schema version a passport declares, so a passport carries its
/// classification with it and a newer version cannot move its bytes.
///
/// The test is kept, pointed at the mechanism rather than the defect, because
/// the hazard is what justifies the design. It shows the thing the version axis
/// prevents: one entry's difference is enough to move the served bytes, and a
/// signature is a commitment to bytes.
///
/// **It is not a regression guard for the fix, and cannot be one yet.** Every
/// battery schema version currently carries identical classes — deliberately,
/// since no passport has been published under any of them — so no two versions
/// disagree about anything and no test can distinguish "use the passport's
/// version" from "use the current version". The first genuine divergence will
/// be the first reclassification made after a passport exists, and that is the
/// point at which this test should be replaced by one that pins an old
/// passport's bytes against a newer version's map.
#[test]
fn one_reclassified_field_is_enough_to_move_the_served_bytes() {
    let before = battery_policy();
    assert_eq!(
        before.field_disclosure.get("sohMethodology"),
        Some(&Disclosure::Restricted),
        "fixture assumption: sohMethodology is restricted in the current schema"
    );

    let data = json!({
        "gtin": "09506000134352",
        "sohMethodology": "IEC 62660-1:2018",
    });

    let served_before = filter_payload(&data, &before, Audience::Public).filtered_data;
    assert!(
        served_before.get("sohMethodology").is_none(),
        "restricted today, so the public view must not carry it"
    );

    // One delegated act later: the same field is public.
    let mut after = battery_policy();
    after
        .field_disclosure
        .insert("sohMethodology".into(), Disclosure::Public);
    let served_after = filter_payload(&data, &after, Audience::Public).filtered_data;

    assert_eq!(
        served_after.get("sohMethodology"),
        Some(&json!("IEC 62660-1:2018")),
        "reclassified to public, so the public view must now carry it"
    );

    // The hazard, stated as an assertion: same data, same audience, same
    // disclosure-set key — different bytes, from one entry's difference. This
    // is why the class map must travel with the passport rather than be looked
    // up fresh at serve time.
    assert_ne!(
        serde_json::to_string(&served_before).unwrap(),
        serde_json::to_string(&served_after).unwrap(),
        "if these were equal the version axis would buy nothing"
    );
}

/// `for_schema_version` classifies a product group's payload and nothing else,
/// so a full passport filtered through it serves every envelope field. That is
/// the gap `for_passport` closes, and the assertion below is the reason it
/// exists rather than a preference about where composition lives.
#[test]
fn for_passport_classifies_the_envelope_where_for_schema_version_does_not() {
    let product_group_only = ProductGroupAccessPolicy::for_schema_version("battery", "2.6.0")
        .expect("battery 2.6.0 is embedded");
    let whole_passport =
        ProductGroupAccessPolicy::for_passport("battery", "2.6.0").expect("same schema");

    // `batchId` is an envelope field. A product group's schema never mentions
    // it, so the schema-only policy resolves it to its `Public` default.
    assert_eq!(
        product_group_only.disclosure_for_path(&["batchId"], DocumentScope::Envelope),
        Disclosure::Public,
        "if this is ever non-public, `for_passport` has stopped being necessary"
    );
    assert_eq!(
        whole_passport.disclosure_for_path(&["batchId"], DocumentScope::Envelope),
        Disclosure::Restricted
    );

    // And the product group's own classes survive the composition — the point
    // is to gain the envelope's without losing the payload's.
    assert_eq!(
        whole_passport.disclosure_for_path(&["cathodeMaterial"], DocumentScope::ProductGroupData),
        Disclosure::Restricted
    );
    assert_eq!(
        whole_passport.disclosure_for_path(&["batteryChemistry"], DocumentScope::ProductGroupData),
        Disclosure::Public
    );
}

#[test]
fn for_passport_fails_closed_on_an_unknown_product_group_or_version() {
    assert!(ProductGroupAccessPolicy::for_passport("battery", "not-a-version").is_none());
    assert!(ProductGroupAccessPolicy::for_passport("no-such-group", "1.0.0").is_none());
}
