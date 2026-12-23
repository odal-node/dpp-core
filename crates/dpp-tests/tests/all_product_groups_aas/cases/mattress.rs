//! The `mattress` case.

use dpp_domain::identifier::ProductIdentifier;
use dpp_domain::{Gtin, MattressData, ProductGroup, ProductGroupData};

use super::shared::{Case, VALID_GTIN, svhc};

fn mattress_data() -> MattressData {
    MattressData {
        product_identifier: ProductIdentifier::gs1(Gtin::parse(VALID_GTIN).unwrap()),
        primary_material: "upholstered".into(),
        country_of_origin: "SE".into(),
        co2e_per_unit_kg: Some(48.0),
        recycled_content_pct: Some(12.0),
        repairability_score: Some(3.0),
        svhc_substances: Some(vec![svhc()]),
        disassembly_instructions_url: Some("https://acme.example.com/mattress".into()),
        end_of_life_instructions: Some("Separate foam from steel coils and recycle".into()),
    }
}

/// No AAS template of its own: mattresses are provisional, so the
/// generic projection is the correct output and a typed mapper would
/// fail `only_in_force_product_groups_carry_a_typed_mapper`.
pub(super) fn case() -> Case {
    (
        ProductGroup::Mattress,
        ProductGroupData::Mattress(mattress_data()),
        "1.0.0",
        "ProductGroupData",
    )
}
