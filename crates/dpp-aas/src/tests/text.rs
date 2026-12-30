//! The characters an exported text may hold.

use super::super::*;
use super::common::*;
use dpp_domain::{DisclosureSet, LocalizedText, ProductGroup, ProductGroupData};

fn refusal(result: Result<AasEnvironment, AasError>) -> Option<(String, char)> {
    match result {
        Ok(_) => None,
        Err(AasError::UnwritableCharacter {
            id_short,
            character,
        }) => Some((id_short, character)),
        Err(other) => panic!("expected UnwritableCharacter, got {other:?}"),
    }
}

fn named(product_name: &str) -> Option<(String, char)> {
    let mut passport = minimal_passport(ProductGroup::Battery);
    passport.product_name = product_name.to_owned();
    refusal(build_aas_environment(
        &passport,
        identity_of(&passport),
        DisclosureSet::PUBLIC,
    ))
}

/// The edges of the ranges the AAS metamodel takes, each side of each.
#[test]
fn a_text_is_exported_when_xml_can_write_all_of_it() {
    for c in [
        '\u{9}',
        '\u{A}',
        '\u{D}',
        ' ',
        '~',
        '\u{7F}',
        '\u{9F}',
        '\u{D7FF}',
        '\u{E000}',
        '\u{FFFD}',
        '\u{10000}',
        '\u{10FFFF}',
    ] {
        assert_eq!(named(&format!("Pack{c}7")), None, "{c:?} is allowed");
    }
    for c in [
        '\0', '\u{8}', '\u{B}', '\u{C}', '\u{E}', '\u{1F}', '\u{FFFE}', '\u{FFFF}',
    ] {
        assert_eq!(
            named(&format!("Pack{c}7")),
            Some(("productName".to_owned(), c)),
            "{c:?} is not allowed"
        );
    }
}

/// The name says where to look, in each place a passport's text ends up.
#[test]
fn the_refusal_names_the_text_that_holds_it() {
    let build = |passport: &dpp_domain::Passport| {
        refusal(build_aas_environment(
            passport,
            identity_of(passport),
            DisclosureSet::PUBLIC,
        ))
    };

    let mut passport = minimal_passport(ProductGroup::Battery);
    passport.serial_number = Some("SN\u{1}".into());
    passport.batch_id = None;
    let (name, c) = build(&passport).expect("a battery's serial number is public");
    assert_eq!((name.as_str(), c), ("serialId", '\u{1}'));

    let mut passport = minimal_passport(ProductGroup::Battery);
    passport.materials[0].name = "Alu\u{2}".into();
    let (_, c) = build(&passport).expect("a material's name is exported inside a collection");
    assert_eq!(c, '\u{2}');

    let mut passport = minimal_passport(ProductGroup::Battery);
    let mut battery = battery_data_with_due_diligence();
    battery.extinguishing_agent =
        Some(LocalizedText::new([("en-IE", "Dry\u{3} powder".to_owned())]).expect("a text"));
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(battery)));
    let (name, c) = build(&passport).expect("a language text");
    assert_eq!((name.as_str(), c), ("extinguishingAgent", '\u{3}'));
}

/// A caller names an asset that is not a product, and that name is a text too.
#[test]
fn an_asset_name_with_such_a_character_is_refused_in_both_exports() {
    let passport = minimal_passport(ProductGroup::Battery);
    let report = sample_unsold_goods_report();
    for (name, expected) in [
        ("assetKey", None),
        ("asset\u{1}Key", Some(("asset\u{1}Key".to_owned(), '\u{1}'))),
    ] {
        let value = "urn:odal-node:asset:1";
        let identity = AssetIdentity::Named { name, value };
        assert_eq!(
            refusal(build_aas_environment(
                &passport,
                identity,
                DisclosureSet::PUBLIC
            )),
            expected
        );
        assert_eq!(
            refusal(build_unsold_goods_environment(&report, name, value)),
            expected
        );
    }
}

/// The name of every element, at any depth.
fn names(elements: &[AasSubmodelElement]) -> Vec<&str> {
    elements
        .iter()
        .flat_map(|element| match element {
            AasSubmodelElement::SubmodelElementCollection(c) => {
                [vec![c.id_short.as_str()], names(&c.value)].concat()
            }
            other => vec![other.id_short()],
        })
        .collect()
}

/// A member's name that comes from outside never becomes the name of an element, so it
/// cannot carry such a character into one: at any depth it is kept in a text, where every
/// text is checked.
#[test]
fn a_member_name_with_such_a_character_never_names_an_element() {
    let data = serde_json::json!({
        "a\u{1}b": 1, "plant": { "a\u{FFFF}b": "a value", "city": "Graz" }
    });
    let submodel = map_dpp_to_aas_submodel("urn:odal-node:submodel:1", &data);
    assert_eq!(
        names(&submodel.submodel_elements),
        ["plant", "city", "otherMembers", "otherMembers"]
    );
}

/// The same through the whole export, for the two payloads that reach it untyped. The masking
/// drops a member no policy names, so only one inside a public field gets as far as an element's
/// text. JSON escapes U+0001 there; U+FFFF, which it does not escape, is refused.
#[test]
fn an_untyped_payload_never_names_an_element_with_such_a_character() {
    let export = |data: ProductGroupData| {
        let mut passport = minimal_passport(ProductGroup::Battery);
        passport.product_group_data = Some(data);
        build_aas_environment(&passport, identity_of(&passport), DisclosureSet::PUBLIC)
    };
    let exported_names = |environment: &AasEnvironment| -> Vec<String> {
        let submodel = environment
            .submodels
            .iter()
            .find(|submodel| submodel.id_short == "ProductGroupData")
            .expect("the group's own submodel");
        names(&submodel.submodel_elements)
            .into_iter()
            .map(str::to_owned)
            .collect()
    };
    for (member, refused) in [
        ("a\u{1}b", None),
        ("a\u{FFFF}b", Some(("otherMembers".to_owned(), '\u{FFFF}'))),
    ] {
        let unmodelled = serde_json::json!({ "productGroup": "candles", member: 1 });
        let environment =
            export(serde_json::from_value(unmodelled).expect("a group without a model"))
                .expect("no member is left");
        assert!(exported_names(&environment).is_empty());

        let result = export(ProductGroupData::Unread {
            product_group: ProductGroup::Battery,
            payload: serde_json::json!({
                "productGroup": "battery",
                member: 1,
                "manufacturingPlace": { "city": "Graz", member: 1 }
            }),
            reason: "not read".into(),
        });
        if let Ok(environment) = &result {
            assert_eq!(
                exported_names(environment),
                ["manufacturingPlace", "city", "otherMembers"]
            );
        }
        assert_eq!(refusal(result), refused);
    }
}

#[test]
fn a_disclosure_with_such_a_text_is_refused_too() {
    let mut report = sample_unsold_goods_report();
    report.measures_taken.push('\u{B}');
    let refused = build_unsold_goods_environment(&report, "assetKey", "urn:odal-node:asset:1");
    assert_eq!(
        refusal(refused),
        Some(("measuresTaken".to_owned(), '\u{B}'))
    );
}

#[test]
fn the_message_names_the_character_by_its_code_point() {
    let error = AasError::UnwritableCharacter {
        id_short: "productName".into(),
        character: '\u{1}',
    };
    assert_eq!(
        error.to_string(),
        "the text of 'productName' holds U+0001, which no AAS document can hold"
    );
}
