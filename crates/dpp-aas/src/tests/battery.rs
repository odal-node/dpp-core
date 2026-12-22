//! The battery submodels.

use super::super::*;
use super::common::*;
use dpp_domain::Audience;
use dpp_domain::{ProductGroup, ProductGroupData};

#[test]
fn build_aas_with_battery_product_group_data_adds_sixth_submodel() {
    let mut passport = minimal_passport(ProductGroup::Battery);
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(
        battery_data_with_due_diligence(),
    )));

    let (shell, submodels) =
        build_aas_from_passport(&passport, identity_of(&passport), Audience::Public)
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
    let has_chemistry = battery_sub.submodel_elements.iter().any(|e| match e {
        AasSubmodelElement::Property(p) => p.id_short == "batteryChemistry",
        _ => false,
    });
    assert!(has_chemistry, "batteryChemistry property missing");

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

    let (_, submodels) = build_aas_from_passport(
        &passport,
        identity_of(&passport),
        Audience::LegitimateInterest,
    )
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
        build_aas_from_passport(&passport, identity_of(&passport), Audience::Public)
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
        passport.product_group_data = Some(ProductGroupData::Battery(Box::new(data)));
        passport
    };

    let refused = passport_with(MAX_LANG_STRING_TEXT_CHARS + 1);
    for audience in [Audience::Public, Audience::LegitimateInterest] {
        match build_aas_from_passport(&refused, identity_of(&refused), audience) {
            Err(AasError::LanguageTextTooLong {
                id_short,
                language,
                length,
            }) => {
                assert_eq!(id_short, "notInUseTemperatureRangeTest", "{audience:?}");
                assert_eq!(language, "ga-IE", "{audience:?}");
                assert_eq!(length, MAX_LANG_STRING_TEXT_CHARS + 1, "{audience:?}");
            }
            Err(other) => panic!("{audience:?}: expected LanguageTextTooLong, got {other:?}"),
            Ok(_) => panic!("{audience:?}: the export must be refused whole, not in part"),
        }
    }

    let fits = passport_with(MAX_LANG_STRING_TEXT_CHARS);
    let (_, submodels) = build_aas_from_passport(&fits, identity_of(&fits), Audience::Public)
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
