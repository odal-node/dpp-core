//! How the generic mapper names, types and leaves out what it is given.

use serde_json::json;

use super::super::*;
use crate::mapper::{members, members_not_in, set_value_type};
use crate::property::opt_enum_wire_str;

fn names(elements: &[AasSubmodelElement]) -> Vec<&str> {
    elements.iter().map(AasSubmodelElement::id_short).collect()
}

/// The property called `name` at the top of `elements`.
fn property<'a>(elements: &'a [AasSubmodelElement], name: &str) -> &'a AasProperty {
    elements
        .iter()
        .find_map(|element| match element {
            AasSubmodelElement::Property(p) if p.id_short == name => Some(p),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no property {name}"))
}

/// AAS takes a letter first, then letters, digits and `_`, two to 128 characters of them.
/// A member named otherwise is kept as text in one element, with its name.
#[test]
fn a_member_whose_name_cannot_be_an_id_short_is_kept_as_text() {
    let longest = "a".repeat(128);
    for name in ["ab", "a_1", longest.as_str()] {
        let submodel = map_dpp_to_aas_submodel("urn:test", &json!({ (name): 1 }));
        assert_eq!(names(&submodel.submodel_elements), [name]);
    }

    let too_long = "a".repeat(129);
    for name in [
        "a",
        "1a",
        "_a",
        "a-b",
        "a b",
        "\u{e4}b",
        "otherMembers",
        too_long.as_str(),
    ] {
        let member = json!({ (name): 1 });
        let submodel = map_dpp_to_aas_submodel("urn:test", &member);
        assert_eq!(
            names(&submodel.submodel_elements),
            ["otherMembers"],
            "{name}"
        );
        let text = &property(&submodel.submodel_elements, "otherMembers").value;
        let kept: serde_json::Value = serde_json::from_str(text).unwrap();
        assert_eq!(kept, member);
    }
}

/// What a typed mapper did not write by hand is added, once, and the product identifier is
/// left to the submodel that states it.
#[test]
fn only_the_members_not_written_yet_are_added() {
    let data = json!({
        "productIdentifier": "09506000134352",
        "written": "by hand",
        "added": "later",
        "unset": null
    });
    let written = [string_property("written", "by hand", None)];
    assert_eq!(names(&members_not_in(&written, &data)), ["added"]);
}

/// A date is text in JSON. The mapper of the type names it, wherever it stands.
#[test]
fn a_type_is_given_to_the_named_property_at_any_depth_and_to_no_other() {
    let data = json!({
        "recordedAt": "2026-03-01",
        "note": "2026-03-01",
        "inner": { "recordedAt": "2026-03-02", "note": "2026-03-02" }
    });
    let mut elements = members(&data, |_| true);
    set_value_type(&mut elements, "recordedAt", &AasDataType::Date);

    let inner = elements
        .iter()
        .find_map(|element| match element {
            AasSubmodelElement::SubmodelElementCollection(c) => Some(&c.value),
            _ => None,
        })
        .expect("the inner object is a collection");
    for level in [&elements, inner] {
        assert_eq!(property(level, "recordedAt").value_type, AasDataType::Date);
        assert_eq!(property(level, "note").value_type, AasDataType::String);
    }
}

#[test]
fn an_optional_value_is_written_as_its_wire_text_or_not_at_all() {
    let status = Some(dpp_domain::BatteryStatus::ReUsed);
    assert_eq!(opt_enum_wire_str(&status).as_deref(), Some("re-used"));
    assert_eq!(opt_enum_wire_str(&None::<dpp_domain::BatteryStatus>), None);
    // Not text on the wire, so there is no text to write.
    assert_eq!(opt_enum_wire_str(&Some(5)), None);
}

/// Every group with a template is found under its own key, and each template still names a
/// concept of ours, so each is a placeholder.
#[test]
fn a_template_is_found_by_its_product_group() {
    let battery = product_group_submodel_template("battery").expect("battery has a template");
    assert_eq!(battery.product_group_key, "battery");
    assert!(battery.is_placeholder());
    assert!(product_group_submodel_template("spacecraft").is_none());
    assert!(placeholder_templates().any(|t| t == battery));

    let ratified = SubmodelTemplate {
        semantic_id: "urn:example:somebody-else:1.0",
        ..battery.clone()
    };
    assert!(!ratified.is_placeholder());
}
