//! The battery submodels.

use super::super::*;
use super::common::POINTS_2_AND_4;
use super::common::*;
use dpp_domain::DisclosureSet;
use dpp_domain::{ProductGroup, ProductGroupData};

#[test]
fn build_aas_with_battery_product_group_data_adds_sixth_submodel() {
    let mut passport = minimal_passport(ProductGroup::Battery);
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(
        battery_data_with_due_diligence(),
    )));

    let (shell, submodels) =
        build_aas_from_passport(&passport, identity_of(&passport), DisclosureSet::PUBLIC)
            .expect("masking");
    assert_eq!(
        submodels.len(),
        6,
        "battery product_group data should add a 6th submodel"
    );
    assert_eq!(shell.submodels.len(), 6);

    let battery_sub = submodels
        .iter()
        .find(|s| s.id_short == "BatteryTechnicalData");
    assert!(
        battery_sub.is_some(),
        "BatteryTechnicalData submodel missing"
    );

    let battery_sub = battery_sub.unwrap();
    let chemistry = battery_sub.submodel_elements.iter().find_map(|e| match e {
        AasSubmodelElement::SubmodelElementCollection(c) if c.id_short == "batteryChemistry" => {
            Some(&c.value)
        }
        _ => None,
    });
    assert_eq!(
        chemistry.expect("batteryChemistry missing").len(),
        1,
        "one property for each chemistry"
    );

    let has_co2e = battery_sub.submodel_elements.iter().any(|e| match e {
        AasSubmodelElement::Property(p) => p.id_short == "co2ePerUnitKg",
        _ => false,
    });
    assert!(has_co2e, "co2ePerUnitKg property missing");

    // `dueDiligenceUrl` **must** reach a public projection: Annex XIII point
    // 1(d), "information on responsible sourcing as indicated in the report on
    // battery due diligence policy referred to in Article 52(3)", sits in the
    // publicly accessible tier.
    //
    // This assertion has now been written both ways round, which is the reason
    // it carries its citation. It first asserted presence, was flipped to
    // absence when the field was classified `restricted`, and is flipped back
    // here because that classification did not match the annex. Withholding it
    // is not the safe direction — it makes the public passport omit content the
    // regulation requires to be in it.
    let has_due_diligence_ref = battery_sub.submodel_elements.iter().any(|e| match e {
        AasSubmodelElement::ReferenceElement(r) => r.id_short == "dueDiligenceUrl",
        _ => false,
    });
    assert!(
        has_due_diligence_ref,
        "Annex XIII point 1(d) is public: dueDiligenceUrl must appear in a public projection"
    );
}

/// The same field is present for a caller entitled to it — proof the masking is
/// per-audience rather than a blanket strip of everything non-public.
#[test]
fn restricted_audience_receives_the_restricted_battery_field() {
    let mut passport = minimal_passport(ProductGroup::Battery);
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(
        battery_data_with_due_diligence(),
    )));

    let (_, submodels) = build_aas_from_passport(&passport, identity_of(&passport), POINTS_2_AND_4)
        .expect("buildable");

    let battery_sub = submodels
        .iter()
        .find(|s| s.id_short == "BatteryTechnicalData")
        .expect("battery submodel present");

    assert!(
        battery_sub.submodel_elements.iter().any(|e| match e {
            AasSubmodelElement::ReferenceElement(r) => r.id_short == "dueDiligenceUrl",
            _ => false,
        }),
        "a legitimate-interest caller must still receive dueDiligenceUrl"
    );
}

#[test]
fn unread_battery_data_uses_the_generic_submodel_without_typed_battery_projection() {
    let mut passport = minimal_passport(ProductGroup::Battery);
    let mut payload = serde_json::to_value(battery_data_with_due_diligence())
        .expect("battery fixture serialises");
    payload["productGroup"] = serde_json::Value::String("battery".into());
    payload["productIdentifier"]["gtin"] = serde_json::Value::String("09506000134351".into());
    passport.product_group_data = Some(ProductGroupData::Unread {
        product_group: ProductGroup::Battery,
        payload,
        reason: "GTIN check digit failed".to_owned(),
    });

    let (_, submodels) =
        build_aas_from_passport(&passport, identity_of(&passport), DisclosureSet::PUBLIC)
            .expect("the stored raw payload is projected without claiming typed data");

    assert!(
        submodels
            .iter()
            .any(|submodel| submodel.id_short == "ProductGroupData"),
        "unread data follows the generic projection used for unmodelled groups"
    );
    assert!(
        !submodels
            .iter()
            .any(|submodel| submodel.id_short == "BatteryTechnicalData"),
        "the typed battery mapper must not consume unread data"
    );
}

/// One translation no AAS language string can hold refuses the whole export, not that element.
///
/// The domain takes a text of any length and publishing builds no AAS, so a signed passport can
/// carry one. The refusal then reaches whoever asks for the export: the shell and every
/// submodel are lost with the element, and the plain string the battery also states is no
/// fallback. A text is never cut to fit, so the same passport exports once the text fits.
#[test]
fn one_over_long_translation_refuses_the_whole_export() {
    use dpp_domain::LocalizedText;

    let passport_with = |over: usize| {
        let mut data = battery_data_with_due_diligence();
        data.usable_extinguishing_agent = Some("Class D dry powder".into());
        data.extinguishing_agent =
            Some(LocalizedText::new([("en-IE", "Dry powder".to_owned())]).expect("a text"));
        data.not_in_use_temperature_range_test = Some(
            LocalizedText::new([
                ("en-IE", "IEC 62660-1".to_owned()),
                ("ga-IE", "é".repeat(over)),
            ])
            .expect("a text"),
        );
        let mut passport = minimal_passport(ProductGroup::Battery);
        // The last version that has the plain string beside the text by language.
        passport.schema_version = "2.12.0".into();
        passport.product_group_data = Some(ProductGroupData::Battery(Box::new(data)));
        passport
    };

    let refused = passport_with(MAX_LANG_STRING_TEXT_CHARS + 1);
    for classes in [DisclosureSet::PUBLIC, POINTS_2_AND_4] {
        match build_aas_from_passport(&refused, identity_of(&refused), classes) {
            Err(AasError::LanguageTextTooLong {
                id_short,
                language,
                length,
            }) => {
                assert_eq!(id_short, "notInUseTemperatureRangeTest", "{classes:?}");
                assert_eq!(language, "ga-IE", "{classes:?}");
                assert_eq!(length, MAX_LANG_STRING_TEXT_CHARS + 1, "{classes:?}");
            }
            Err(other) => panic!("{classes:?}: expected LanguageTextTooLong, got {other:?}"),
            Ok(_) => panic!("{classes:?}: the export must be refused whole, not in part"),
        }
    }

    let fits = passport_with(MAX_LANG_STRING_TEXT_CHARS);
    let (_, submodels) = build_aas_from_passport(&fits, identity_of(&fits), DisclosureSet::PUBLIC)
        .expect("a text that fits exports whole");
    let json = serde_json::to_string(&submodels).expect("serialises");
    assert!(
        json.contains("usableExtinguishingAgent"),
        "the plain string"
    );
    assert!(
        json.contains("notInUseTemperatureRangeTest"),
        "the text by language"
    );
}

/// A pack that mixes two chemistries shows both. A passport from before v3.0.0 has one text, and
/// shows it as it was written.
#[test]
fn the_chemistry_projects_in_the_form_the_passport_states_it() {
    use dpp_domain::{BatteryChemistries, BatteryChemistry};

    let chemistry = |stated: BatteryChemistries, version: &str| {
        let mut data = battery_data_with_due_diligence();
        data.battery_chemistry = stated;
        let mut passport = minimal_passport(ProductGroup::Battery);
        passport.schema_version = version.into();
        passport.product_group_data = Some(ProductGroupData::Battery(Box::new(data)));
        let (_, submodels) =
            build_aas_from_passport(&passport, identity_of(&passport), DisclosureSet::PUBLIC)
                .expect("exports");
        let battery = submodels
            .into_iter()
            .find(|s| s.id_short == "BatteryTechnicalData")
            .expect("the battery submodel");
        let element = battery
            .submodel_elements
            .into_iter()
            .find(|e| e.id_short() == "batteryChemistry")
            .expect("the chemistry");
        serde_json::to_value(element).expect("serialises")
    };
    let mixed = BatteryChemistries::new(vec![
        BatteryChemistry::Lfp,
        BatteryChemistry::Other("solid-state".into()),
    ])
    .expect("two chemistries");
    let list = chemistry(mixed, "3.0.0");
    assert_eq!(list["modelType"], "SubmodelElementCollection");
    assert_eq!(list["value"][0]["idShort"], "batteryChemistry_0");
    assert_eq!(list["value"][0]["value"], "lithiumIonLFP");
    assert_eq!(list["value"][1]["value"], "solid-state");

    let text = chemistry(BatteryChemistries::from_earlier_text("LFP"), "2.12.0");
    assert_eq!(text["modelType"], "Property");
    assert_eq!(text["value"], "LFP");
}
