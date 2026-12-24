//! What more than one case is made of.

use dpp_domain::product_group::CriticalRawMaterial;
use dpp_domain::{ProductGroup, ProductGroupData, SvhcSubstance};

/// A group, its data, the schema version of that data and the `idShort` of its submodel.
pub(crate) type Case = (ProductGroup, ProductGroupData, &'static str, &'static str);

pub(crate) const VALID_GTIN: &str = "09506000134352";

pub(super) fn svhc() -> SvhcSubstance {
    SvhcSubstance {
        cas_number: "80-05-7".into(),
        substance_name: "Bisphenol A".into(),
        concentration_pct: 0.12,
        location_in_product: Some("coating".into()),
        scip_notification_id: Some("SCIP-2026-1".into()),
    }
}

pub(super) fn crm() -> CriticalRawMaterial {
    CriticalRawMaterial {
        name: "cobalt".into(),
        cas_number: Some("7440-48-4".into()),
        weight_grams: Some(40.0),
        country_of_origin: Some("CD".into()),
    }
}
