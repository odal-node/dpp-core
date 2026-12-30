//! How long an exported value may be.

use super::super::*;
use super::common::POINTS_2_AND_3;
use super::common::*;
use dpp_domain::identifier::ProductIdentifier;
use dpp_domain::{DisclosureSet, Passport, ProductGroup, ProductGroupData};

fn refusal(result: Result<AasEnvironment, AasError>) -> Option<(String, usize)> {
    match result {
        Ok(_) => None,
        Err(AasError::ValueTooLong { id_short, length }) => Some((id_short, length)),
        Err(other) => panic!("expected ValueTooLong, got {other:?}"),
    }
}

/// A web address of `chars` characters.
fn url(chars: usize) -> String {
    let start = "https://acme.example.com/";
    format!("{start}{}", "a".repeat(chars - start.len()))
}

/// What the export of a battery passport answers once `change` is made to it.
fn changed(change: impl FnOnce(&mut Passport)) -> Option<(String, usize)> {
    let mut passport = minimal_passport(ProductGroup::Battery);
    change(&mut passport);
    let identity = identity_of(&passport);
    refusal(build_aas_environment(&passport, identity, POINTS_2_AND_3))
}

/// Exactly at the limit is written and one character more is refused, wherever a passport's
/// value has one.
#[test]
fn a_value_is_exported_up_to_2000_characters_and_refused_above() {
    for (length, refused) in [(2000, false), (2001, true)] {
        let expected = |name: &str| refused.then(|| (name.to_owned(), length));

        assert_eq!(
            changed(|p| p.manufacturer.did_web_url = Some(url(length))),
            expected("didWebUrl")
        );
        assert_eq!(
            changed(|p| p.serial_number = Some("S".repeat(length))),
            expected("serialId")
        );
        assert_eq!(
            changed(|p| p.batch_id = Some("B".repeat(length))),
            expected("batchId")
        );
        assert_eq!(
            changed(|p| {
                let mut battery = battery_data_with_due_diligence();
                battery.due_diligence_url = Some(url(length));
                p.product_group_data = Some(ProductGroupData::Battery(Box::new(battery)));
            }),
            expected("dueDiligenceUrl")
        );
        assert_eq!(
            changed(|p| {
                let mut battery = battery_data_with_due_diligence();
                battery.product_identifier =
                    ProductIdentifier::identification_link(&url(length)).expect("a link");
                p.product_group_data = Some(ProductGroupData::Battery(Box::new(battery)));
            }),
            expected("identificationLink")
        );
    }
}

/// The schema counts characters, not bytes, and sets no length for the value of a property.
#[test]
fn only_characters_count_and_only_where_aas_sets_a_length() {
    assert_eq!(changed(|p| p.serial_number = Some("é".repeat(2000))), None);
    assert_eq!(changed(|p| p.product_name = "n".repeat(5000)), None);
}

/// A key that is no URI is wrapped in one, which is 22 characters longer.
#[test]
fn a_global_asset_id_is_held_to_the_same_length() {
    let passport = minimal_passport(ProductGroup::Battery);
    for (chars, expected) in [
        (1978, None),
        (1979, Some(("globalAssetId".to_owned(), 2001))),
        // The key itself, before anything is built from it.
        (2001, Some(("assetKey".to_owned(), 2001))),
    ] {
        let value = "v".repeat(chars);
        let identity = AssetIdentity::Named {
            name: "assetKey",
            value: &value,
        };
        assert_eq!(
            refusal(build_aas_environment(
                &passport,
                identity,
                DisclosureSet::PUBLIC
            )),
            expected
        );
    }
}

/// The ids of an unsold-goods shell and its submodel hold the caller's asset value, so they
/// pass the limit before the value does.
#[test]
fn an_unsold_goods_id_is_held_to_the_same_length() {
    let report = sample_unsold_goods_report();
    for (chars, expected) in [
        (1966, None),
        (1967, Some(("UnsoldGoods".to_owned(), 2001))),
        (1970, Some(("UnsoldGoodsDisclosure".to_owned(), 2001))),
    ] {
        let value = format!("urn:{}", "v".repeat(chars - 4));
        assert_eq!(
            refusal(build_unsold_goods_environment(&report, "assetKey", &value)),
            expected,
            "{chars}"
        );
    }
}

#[test]
fn the_message_names_the_element_and_both_lengths() {
    let error = AasError::ValueTooLong {
        id_short: "didWebUrl".into(),
        length: 2001,
    };
    assert_eq!(
        error.to_string(),
        "'didWebUrl' holds a value of 2001 characters, and AAS takes at most 2000 there"
    );
}

/// The key of a reference holds at least one character, and a blank address points nowhere,
/// so it has no element of any kind.
#[test]
fn a_blank_web_address_is_no_reference() {
    for blank in ["", " "] {
        let mut passport = minimal_passport(ProductGroup::Battery);
        passport.manufacturer.did_web_url = Some(blank.into());
        let mut battery = battery_data_with_due_diligence();
        battery.due_diligence_url = Some(blank.into());
        battery.disassembly_instructions_url = Some(blank.into());
        passport.product_group_data = Some(ProductGroupData::Battery(Box::new(battery)));

        let environment = build_aas_environment(&passport, identity_of(&passport), POINTS_2_AND_3)
            .expect("a blank address is no reason to refuse");

        let document = serde_json::to_string(&environment).expect("JSON");
        for name in ["didWebUrl", "dueDiligenceUrl", "disassemblyInstructionsUrl"] {
            assert!(!document.contains(name), "{name} for {blank:?}");
        }
    }
}
