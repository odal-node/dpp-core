//! What `Passport::validate` accepts and what it refuses, field by field.

use super::super::*;
use crate::product_group::{
    BatteryChemistry, BatteryData, CarbonFootprint, ProductGroup, ProductGroupData,
    RepairabilityScore,
};
use crate::status::PassportStatus;
use chrono::Utc;
use uuid::Uuid;

use super::common::make_passport;

#[test]
fn validate_valid_passport_ok() {
    let p = make_passport();
    assert!(p.validate().is_ok());
}

#[test]
fn validate_empty_product_name() {
    let mut p = make_passport();
    p.product_name = "".to_owned();
    let err = p.validate().unwrap_err().to_string();
    assert!(err.contains("product_name"), "got: {err}");
}

/// The placing-on-market date has two homes and they may not contradict.
///
/// It selects which law binds the product, so two answers is two different sets
/// of obligations and nothing downstream can tell which was meant. The envelope
/// field is the one a determination reads; battery's own predates it and is in
/// released schemas.
#[test]
fn validate_rejects_two_disagreeing_placing_on_market_dates() {
    let day = |d: u32| chrono::NaiveDate::from_ymd_opt(2031, 8, d).expect("valid date");
    let mut p = make_passport();
    p.product_group = ProductGroup::Battery;
    p.product_group_data = Some(ProductGroupData::Battery(Box::new(BatteryData {
        placed_on_market_date: Some(day(18)),
        ..crate::test_support::sample_battery_data()
    })));

    p.placed_on_market_date = Some(day(17));
    let err = p.validate().unwrap_err().to_string();
    assert!(
        err.contains("placed_on_market_date") && err.contains("two values"),
        "got: {err}"
    );

    // Agreeing is fine, and so is either one being absent — the envelope field
    // is optional and a passport that declares neither has simply not said.
    p.placed_on_market_date = Some(day(18));
    assert!(p.validate().is_ok(), "{:?}", p.validate());
    p.placed_on_market_date = None;
    assert!(p.validate().is_ok(), "{:?}", p.validate());
}

#[test]
fn validate_empty_manufacturer_name() {
    let mut p = make_passport();
    p.manufacturer.name = "   ".to_owned();
    let err = p.validate().unwrap_err().to_string();
    assert!(err.contains("manufacturer.name"), "got: {err}");
}

#[test]
fn validate_empty_manufacturer_address() {
    let mut p = make_passport();
    p.manufacturer.address = "".to_owned();
    let err = p.validate().unwrap_err().to_string();
    assert!(err.contains("manufacturer.address"), "got: {err}");
}

#[test]
fn validate_invalid_semver() {
    let mut p = make_passport();
    p.schema_version = "v1".to_owned();
    let err = p.validate().unwrap_err().to_string();
    assert!(err.contains("schema_version"), "got: {err}");
}

#[test]
fn validate_rejects_vacuous_semver() {
    // ".5.0" (empty major) and "1.0.abc" (non-numeric patch) previously slipped
    // past the hand-rolled digit check and then silently skipped schema
    // validation downstream.
    for bad in [".5.0", "1.0.abc", "1.0", "1"] {
        let mut p = make_passport();
        p.schema_version = bad.to_owned();
        let err = p.validate().unwrap_err().to_string();
        assert!(
            err.contains("schema_version"),
            "schema_version '{bad}' should be rejected, got: {err}"
        );
    }

    // Pre-release / build metadata are still valid semver and must be accepted.
    let mut p = make_passport();
    p.schema_version = "1.0.0-alpha".to_owned();
    assert!(
        p.validate().is_ok(),
        "pre-release semver should be accepted"
    );
}

#[test]
fn validate_negative_co2e() {
    let mut p = make_passport();
    p.co2e_per_unit = Some(CarbonFootprint::from_kg(-1.0));
    let err = p.validate().unwrap_err().to_string();
    assert!(err.contains("co2e_per_unit"), "got: {err}");
}

#[test]
fn validate_repairability_out_of_range() {
    let mut p = make_passport();
    p.repairability_score = Some(RepairabilityScore::from_scalar(11.0));
    let err = p.validate().unwrap_err().to_string();
    assert!(err.contains("repairability_score"), "got: {err}");
}

#[test]
fn validate_multiple_errors_joined() {
    let mut p = make_passport();
    p.product_name = "".to_owned();
    p.manufacturer.name = "".to_owned();
    p.co2e_per_unit = Some(CarbonFootprint::from_kg(-5.0));
    let err = p.validate().unwrap_err().to_string();
    // All three issues should appear, separated by semicolons
    assert!(err.contains("product_name"), "got: {err}");
    assert!(err.contains("manufacturer.name"), "got: {err}");
    assert!(err.contains("co2e_per_unit"), "got: {err}");
}

#[test]
fn validate_none_optionals_ok() {
    let mut p = make_passport();
    p.co2e_per_unit = None;
    p.repairability_score = None;
    assert!(p.validate().is_ok());
}

#[test]
fn v02_fields_round_trip() {
    let mut p = make_passport();
    let predecessor_id = PassportId(Uuid::now_v7());
    p.version = 2;
    p.supersedes_id = Some(predecessor_id);
    p.retention_until = Some(Utc::now() + chrono::Duration::days(3650));
    p.product_id = Some(Uuid::now_v7());
    p.operator_identifier = Some("DE12345678".to_owned());
    p.facility = Some(FacilitySnapshot {
        scheme: "national".to_owned(),
        value: "FAC-001".to_owned(),
        name: "Plant One".to_owned(),
        country: "DE".to_owned(),
        address: None,
        locality: None,
        region: None,
        identifier: None,
    });

    let json = serde_json::to_string(&p).unwrap();
    let back: Passport = serde_json::from_str(&json).unwrap();
    assert_eq!(back.version, 2);
    assert_eq!(back.supersedes_id, Some(predecessor_id));
    assert!(back.retention_until.is_some());
    assert_eq!(back.operator_identifier.as_deref(), Some("DE12345678"));
    assert_eq!(
        back.facility.as_ref().map(|f| f.value.as_str()),
        Some("FAC-001")
    );
    assert_eq!(
        back.facility.as_ref().map(|f| f.name.as_str()),
        Some("Plant One")
    );
}

#[test]
fn published_to_superseded_is_valid_transition() {
    let mut p = make_passport();
    p.transition_to(PassportStatus::Published).unwrap();
    p.transition_to(PassportStatus::Superseded).unwrap();
    assert_eq!(p.status, PassportStatus::Superseded);
}

#[test]
fn superseded_is_terminal() {
    let mut p = make_passport();
    p.transition_to(PassportStatus::Published).unwrap();
    p.transition_to(PassportStatus::Superseded).unwrap();
    assert!(p.transition_to(PassportStatus::Published).is_err());
    assert!(p.transition_to(PassportStatus::Retired).is_err());
    assert!(p.transition_to(PassportStatus::Draft).is_err());
}

#[test]
fn default_version_is_one_and_skipped_when_none_optional_fields_absent() {
    let p = make_passport();
    let json = serde_json::to_value(&p).unwrap();
    assert_eq!(json["version"], 1);
    assert!(json.get("supersedes_id").is_none() || json["supersedes_id"].is_null());
    assert!(json.get("retentionUntil").is_none() || json["retentionUntil"].is_null());
}

/// A passport whose fibre percentages sum to 50% — a cross-field rule violation
/// that only the schema/rules pass can see.
#[cfg(not(target_arch = "wasm32"))]
fn passport_with_bad_fibre_sum() -> Passport {
    use crate::product_group::{FibreEntry, TextileData};
    let mut p = make_passport();
    p.product_group = ProductGroup::Textile;
    p.product_group_data = Some(ProductGroupData::Textile(Box::new(TextileData {
        fibre_composition: vec![FibreEntry {
            fibre: "cotton".into(),
            pct: 50.0,
            country_of_origin: None,
        }],
        country_of_origin: "DE".into(),
        chemical_compliance_standard: "REACH".into(),
        ..crate::test_support::sample_textile_data()
    })));
    p
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn validate_passport_wires_product_group_data_validation() {
    let err = crate::validation::validate_passport(&passport_with_bad_fibre_sum())
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("fibreComposition") || err.contains("fibre"),
        "expected fibre error from product_group_data validation, got: {err}"
    );
}

/// The other half of the same decision, and the reason the split exists.
///
/// `Passport::validate` is the aggregate's own invariants. Schema conformance
/// needs the versioned registry — `jsonschema`, and through it a blocking HTTP
/// client — so it lives in the policy tier and the aggregate stays buildable on
/// every target. If this test ever fails, the dependency has crept back in.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn validate_alone_does_not_reach_the_schema_registry() {
    assert!(
        passport_with_bad_fibre_sum().validate().is_ok(),
        "Passport::validate must check invariants only — the fibre sum is a \
         schema/rules concern and belongs to validation::validate_passport"
    );
}

#[test]
fn product_group_data_preserved_round_trip() {
    let mut passport = make_passport();
    passport.product_group = ProductGroup::Battery; // keep product_group consistent with the data
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(BatteryData {
        state_of_health_pct: Some(Some(95.3)),
        rated_capacity_kwh: Some(32.0),
        ..crate::test_support::sample_battery_data()
    })));
    let json = serde_json::to_string(&passport).unwrap();
    let back: Passport = serde_json::from_str(&json).unwrap();
    if let Some(ProductGroupData::Battery(ref b)) = back.product_group_data {
        assert_eq!(b.battery_chemistry.as_slice(), [BatteryChemistry::Lfp]);
        assert_eq!(b.state_of_health_pct, Some(Some(95.3)));
    } else {
        panic!("expected Battery product_group data");
    }
}

/// The JSON pointers `validate` reports, one per failed field, so a test can name
/// the field that failed and not only the message it carries.
fn validation_fields(passport: &Passport) -> Vec<String> {
    match passport.validate() {
        Err(crate::error::dpp::DppError::Validation(errors)) => {
            errors.errors.into_iter().map(|e| e.field).collect()
        }
        other => panic!("expected a validation error, got {other:?}"),
    }
}

/// The sample passport with the facility and the responsible operator the full
/// sample carries, so a test varies one country and sees exactly one failure.
fn passport_with_a_facility_and_operator() -> Passport {
    let full = crate::test_support::fully_populated_passport();
    Passport {
        facility: full.facility,
        responsible_operator: full.responsible_operator,
        ..make_passport()
    }
}

/// A facility country is checked the way the manufacturer's is: membership in the
/// assigned ISO 3166-1 alpha-2 set. `UK` and `EU` are assigned-looking but not
/// assigned; `de` and `DEU` are the right country in the wrong shape.
#[test]
fn validate_refuses_an_unassigned_facility_country() {
    for code in ["UK", "de", "DEU", "EU", ""] {
        let mut passport = passport_with_a_facility_and_operator();
        passport
            .facility
            .as_mut()
            .expect("the sample passport has a facility")
            .country = code.to_owned();
        let json = serde_json::to_value(&passport).expect("serialise");
        assert_eq!(
            json.pointer("/facility/country"),
            Some(&serde_json::json!(code))
        );
        assert_eq!(
            validation_fields(&passport),
            ["/facility/country"],
            "country {code:?}"
        );
    }
}

/// The responsible operator's country sits one level down, under the snapshot's
/// `operator` key, so the pointer is `/responsibleOperator/operator/country`.
#[test]
fn validate_refuses_an_unassigned_responsible_operator_country() {
    for code in ["UK", "de", "DEU", "EU", ""] {
        let mut passport = passport_with_a_facility_and_operator();
        passport
            .responsible_operator
            .as_mut()
            .expect("the sample passport has a responsible operator")
            .operator
            .country = code.to_owned();
        let json = serde_json::to_value(&passport).expect("serialise");
        assert_eq!(
            json.pointer("/responsibleOperator/operator/country"),
            Some(&serde_json::json!(code))
        );
        assert_eq!(
            validation_fields(&passport),
            ["/responsibleOperator/operator/country"],
            "country {code:?}"
        );
    }
}

#[test]
fn validate_accepts_an_assigned_facility_and_operator_country() {
    let mut passport = passport_with_a_facility_and_operator();
    passport.facility.as_mut().expect("facility").country = "DE".to_owned();
    passport
        .responsible_operator
        .as_mut()
        .expect("responsible operator")
        .operator
        .country = "DE".to_owned();
    assert!(passport.validate().is_ok(), "{:?}", passport.validate());
}

/// Validation runs at write time only. A record stored with an unassigned facility
/// country was signed before the check existed, and it must still read.
#[test]
fn a_stored_passport_with_an_unassigned_facility_country_still_reads() {
    let mut passport = passport_with_a_facility_and_operator();
    passport.facility.as_mut().expect("facility").country = "UK".to_owned();
    let doc = serde_json::to_value(&passport).expect("serialise");
    let back = Passport::from_stored(
        doc,
        &crate::schemas::lens::LensRegistry::new(),
        &crate::catalog::ProductGroupCatalog::new(),
    )
    .expect("a stored record with an unassigned country reads");
    assert_eq!(back.facility.expect("facility").country, "UK");
}

/// The sample passport with one of the manufacturer's three contact fields set.
fn passport_with_manufacturer_contact(
    set: impl FnOnce(&mut crate::manufacturer::ManufacturerInfo),
) -> Passport {
    let mut passport = make_passport();
    set(&mut passport.manufacturer);
    passport
}

/// Reg. (EU) 2023/1542 Art. 38(7) asks for a web address, and a relative one is
/// no address a reader can open: only an absolute `http` or `https` URL is kept.
#[test]
fn validate_refuses_a_website_that_is_not_an_absolute_web_url() {
    for website in [
        "",
        "   ",
        "www.example.com",
        "/contact",
        "ftp://example.com",
        "mailto:info@example.com",
        "https://",
    ] {
        let passport = passport_with_manufacturer_contact(|m| m.website = Some(website.to_owned()));
        assert_eq!(
            validation_fields(&passport),
            ["/manufacturer/website"],
            "website {website:?}"
        );
    }
}

#[test]
fn validate_refuses_an_email_without_one_at_sign_with_text_on_each_side() {
    for email in [
        "",
        "   ",
        "info.example.com",
        "@example.com",
        "info@",
        "@",
        "a@b@example.com",
        "info@@example.com",
    ] {
        let passport = passport_with_manufacturer_contact(|m| m.email = Some(email.to_owned()));
        assert_eq!(
            validation_fields(&passport),
            ["/manufacturer/email"],
            "email {email:?}"
        );
    }
}

/// Annex VI Part A(b) of Regulation (EU) 2026/405 names the telephone number and
/// no format for it, so only a blank one is refused.
#[test]
fn validate_refuses_a_blank_telephone_and_no_other() {
    for telephone in ["", "   ", "\t"] {
        let passport =
            passport_with_manufacturer_contact(|m| m.telephone = Some(telephone.to_owned()));
        assert_eq!(
            validation_fields(&passport),
            ["/manufacturer/telephone"],
            "telephone {telephone:?}"
        );
    }
    for telephone in [
        "+49 30 1234567",
        "030/1234567",
        "ext. 12",
        "0049-30-1234567",
    ] {
        let passport =
            passport_with_manufacturer_contact(|m| m.telephone = Some(telephone.to_owned()));
        assert!(passport.validate().is_ok(), "telephone {telephone:?}");
    }
}

#[test]
fn validate_accepts_a_valid_website_email_and_telephone_and_their_absence() {
    let passport = passport_with_manufacturer_contact(|m| {
        m.website = Some("https://acme.example.com/contact".to_owned());
        m.email = Some("info@acme.example.com".to_owned());
        m.telephone = Some("+49 30 1234567".to_owned());
    });
    assert!(passport.validate().is_ok(), "{:?}", passport.validate());
    assert!(make_passport().validate().is_ok());
}

/// Each failure is its own error at its own pointer.
#[test]
fn validate_reports_all_three_contact_failures_separately() {
    let passport = passport_with_manufacturer_contact(|m| {
        m.website = Some("/contact".to_owned());
        m.email = Some("info.example.com".to_owned());
        m.telephone = Some(" ".to_owned());
    });
    assert_eq!(
        validation_fields(&passport),
        [
            "/manufacturer/website",
            "/manufacturer/email",
            "/manufacturer/telephone"
        ]
    );
}

/// Validation runs at write time only. A record stored with a relative website
/// was signed before the check existed, and it must still read.
#[test]
fn a_stored_passport_with_an_invalid_website_still_reads() {
    let mut passport = make_passport();
    passport.manufacturer.website = Some("www.example.com".to_owned());
    let doc = serde_json::to_value(&passport).expect("serialise");
    let back = Passport::from_stored(
        doc,
        &crate::schemas::lens::LensRegistry::new(),
        &crate::catalog::ProductGroupCatalog::new(),
    )
    .expect("a stored record with a relative website reads");
    assert_eq!(
        back.manufacturer.website.as_deref(),
        Some("www.example.com")
    );
}
