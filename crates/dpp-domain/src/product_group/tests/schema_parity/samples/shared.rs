//! The values that more than one sample is made of.

use chrono::{DateTime, NaiveDate, TimeZone, Utc};

use crate::identifier::ProductIdentifier;
use crate::product_group::{CriticalRawMaterial, SvhcSubstance};

pub(in crate::product_group::tests) fn gs1_identifier() -> ProductIdentifier {
    ProductIdentifier::gs1(crate::Gtin::parse("09506000134352").expect("valid GTIN literal"))
}

pub(in crate::product_group::tests) fn on() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 6, 1).expect("valid date")
}

pub(in crate::product_group::tests) fn at() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0)
        .single()
        .expect("valid instant")
}

pub(in crate::product_group::tests) fn svhc() -> SvhcSubstance {
    SvhcSubstance {
        cas_number: "117-81-7".into(),
        substance_name: "DEHP".into(),
        concentration_pct: 0.1,
        location_in_product: Some("trim".into()),
        scip_notification_id: Some("00000000-0000-4000-8000-000000000002".into()),
    }
}

pub(in crate::product_group::tests) fn critical_raw_material() -> CriticalRawMaterial {
    CriticalRawMaterial {
        name: "cobalt".into(),
        cas_number: Some("7440-48-4".into()),
        weight_grams: Some(12.5),
        country_of_origin: Some("CD".into()),
    }
}
