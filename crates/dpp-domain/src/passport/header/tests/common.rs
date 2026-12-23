//! The passports the header tests start from.

use chrono::{TimeZone as _, Utc};

use super::super::PassportHeader;
use crate::facility::FacilitySnapshot;
use crate::operator::{
    OperatorRole, ResponsibilityBasis, ResponsibleOperator, ResponsibleOperatorSnapshot,
};
use crate::passport::{Passport, PassportId};
use crate::product_group::{ProductGroup, ProductGroupData};
use crate::status::PassportStatus;
use crate::test_support::{sample_battery_data, sample_passport, sample_textile_data};

/// An LEI whose check digits hold.
pub(super) const LEI: &str = "529900T8BM49AURSDO55";
/// The data carrier link of the sample GTIN.
pub(super) const CARRIER: &str = "https://id.example/01/09506000134352/21/A1";
/// A reference standard a caller might name. It is no real one.
pub(super) const SCHEMA: &str = "urn:example:passport-schema";

/// A published, item-level textile passport that records every value a header
/// takes. Textile, because no act fixes a level for it.
pub(super) fn published() -> Passport {
    let mut passport = sample_passport();
    passport.id = PassportId(uuid::Uuid::from_u128(
        0x0190_f3a2_7b1c_7def_8a1b_2c3d_4e5f_6a7b,
    ));
    passport.product_group_data = Some(ProductGroupData::Textile(Box::new(sample_textile_data())));
    passport.status = PassportStatus::Published;
    passport.qr_code_url = Some(CARRIER.to_owned());
    passport.updated_at = Utc.with_ymd_and_hms(2026, 3, 4, 5, 6, 7).unwrap();
    passport.content_specifications = vec!["https://example.com/spec/1.0.0".to_owned()];
    passport.responsible_operator = Some(operator(Some("lei"), Some(LEI)));
    passport.facility = Some(facility("gln", "4012345000009"));
    passport
}

/// [`published`], as a battery, whose level an act fixes at item.
pub(super) fn battery() -> Passport {
    let mut passport = published();
    passport.product_group = ProductGroup::Battery;
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(sample_battery_data())));
    passport
}

/// A responsible operator holding the legacy identifier pair given.
pub(super) fn operator(scheme: Option<&str>, value: Option<&str>) -> ResponsibleOperatorSnapshot {
    ResponsibleOperatorSnapshot {
        operator: ResponsibleOperator {
            did: "did:web:operator.example.com".to_owned(),
            name: "Example Operator".to_owned(),
            role: OperatorRole::Manufacturer,
            eu_operator_id: value.map(str::to_owned),
            eu_operator_id_scheme: scheme.map(str::to_owned),
            identifier: None,
            country: "DE".to_owned(),
            registered_trade_name: None,
            postal_address: None,
            electronic_address: None,
        },
        basis: ResponsibilityBasis::MarketSurveillanceArt4,
    }
}

/// A facility holding the legacy identifier pair given.
pub(super) fn facility(scheme: &str, value: &str) -> FacilitySnapshot {
    FacilitySnapshot {
        scheme: scheme.to_owned(),
        value: value.to_owned(),
        name: "Example Plant".to_owned(),
        country: "DE".to_owned(),
        address: None,
        locality: None,
        region: None,
        identifier: None,
    }
}

/// The header of a passport that has one.
pub(super) fn header(passport: &Passport) -> PassportHeader {
    PassportHeader::from_passport(passport, SCHEMA).expect("the passport has a header")
}
