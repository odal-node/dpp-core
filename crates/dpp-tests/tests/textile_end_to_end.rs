//! End-to-end integration test: Textile DPP lifecycle.
//!
//! This test exercises the full lifecycle of a textile Digital Product Passport
//! across multiple dpp-core crates:
//!
//! 1. Create a Passport with TextileData (dpp-domain)
//! 2. Validate product group data against the v1.1.0 textile schema (dpp-domain::schemas)
//! 3. Parse a GS1 Digital Link for the product (dpp-digital-link)
//! 4. Map the passport to an AAS submodel (dpp-digital-link::aas)
//! 5. Issue a Verifiable Credential for a repairer (dpp-crypto)
//! 6. Verify the credential and apply audience filtering (dpp-crypto)
//! 7. Serialise / deserialise the full passport round-trip

use chrono::Utc;
use dpp_aas::map_dpp_to_aas_submodel;
use dpp_digital_link::DigitalLink;
use dpp_domain::access::{DocumentScope, ProductGroupAccessPolicy, filter_by_classes_in_scope};
use dpp_domain::{
    CarbonFootprint, DisclosureSet, FibreEntry, Gtin, ManufacturerInfo, MaterialEntry, Passport,
    ProductGroup, ProductGroupData, RepairabilityScore, SvhcSubstance, TextileData,
    identifier::ProductIdentifier,
};
use dpp_tests::fixtures::{POINTS_2_AND_4, base_passport};
use dpp_vc::credential::verify_credential_claims;
use dpp_vc::credential::{CredentialBuilder, CredentialRole, DppCredentialSubject};

/// Build a realistic textile passport for testing.
fn make_textile_passport() -> Passport {
    let now = Utc::now();
    Passport {
        batch_id: Some("LOT-2026-T-0451".into()),
        serial_number: None,
        product_name: "EcoWeave Organic Cotton T-Shirt".into(),
        manufacturer: ManufacturerInfo {
            name: "EcoTextile GmbH".into(),
            address: "Friedrichstraße 123, 10117 Berlin, DE".into(),
            country: Some("DE".into()),
            did_web_url: Some("https://ecotextile.example.com/.well-known/did.json".into()),
            registered_trade_mark: None,
            identifier: None,
            registered_trade_name: None,
            electronic_address: None,
            website: None,
            email: None,
            telephone: None,
        },
        materials: vec![
            MaterialEntry {
                name: "Organic Cotton".into(),
                weight_kg: 0.18,
                recycled_pct: None,
                country_of_origin: Some("IN".into()),
            },
            MaterialEntry {
                name: "Recycled Polyester".into(),
                weight_kg: 0.07,
                recycled_pct: Some(100.0),
                country_of_origin: Some("DE".into()),
            },
        ],
        co2e_per_unit: Some(CarbonFootprint::from_kg(8.5)),
        repairability_score: Some(RepairabilityScore::from_scalar(6.5)),
        created_at: now,
        updated_at: now,
        ..base_passport(
            ProductGroup::Textile,
            ProductGroupData::Textile(Box::new(TextileData {
                product_identifier: ProductIdentifier::gs1(
                    Gtin::parse("09506000134352").expect("valid GTIN literal"),
                ),
                fibre_composition: vec![
                    FibreEntry {
                        fibre: "cotton".into(),
                        pct: 72.0,
                        country_of_origin: Some("IN".into()),
                    },
                    FibreEntry {
                        fibre: "recycled_polyester".into(),
                        pct: 28.0,
                        country_of_origin: Some("DE".into()),
                    },
                ],
                country_of_origin: "BD".into(),
                care_instructions: "Machine wash 30°C, do not tumble dry, iron low".into(),
                chemical_compliance_standard: "OEKO-TEX 100".into(),
                recycled_content_pct: Some(28.0),
                carbon_footprint_kg_co2e: Some(8.5),
                water_use_litres: Some(2700.0),
                microplastic_shedding_mg_per_wash: Some(12.5),
                repair_score: Some(6.5),
                durability_score: Some(7.5),
                expected_wash_cycles: Some(50),
                country_of_raw_material_origin: Some("IN".into()),
                svhc_substances: Some(vec![SvhcSubstance {
                    cas_number: "80-05-7".into(),
                    substance_name: "Bisphenol A".into(),
                    concentration_pct: 0.15,
                    location_in_product: Some("coating".into()),
                    scip_notification_id: Some("SCIP-2025-001234".into()),
                }]),
                allergens: None,
                substances_of_concern: None,
                recyclability_class: Some("mono-material".into()),
                end_of_life_instructions: Some("Return to store for textile recycling".into()),
                reuse_condition: None,
                prior_use_cycles: Some(0),
                disassembly_instructions: Some(
                    "Remove buttons, separate layers by colour group".into(),
                ),
                spare_parts_available: Some(true),
                product_weight_grams: Some(250.0),
                repair_history_url: None,
                repair_count: None,
                pef_score: None,
            })),
            "1.1.0",
        )
    }
}

#[test]
fn textile_passport_serialisation_round_trip() {
    let passport = make_textile_passport();
    let json = serde_json::to_value(&passport).unwrap();
    let back: Passport = serde_json::from_value(json.clone()).unwrap();

    assert_eq!(back.id, passport.id);
    assert_eq!(back.product_name, "EcoWeave Organic Cotton T-Shirt");
    assert_eq!(back.product_group, ProductGroup::Textile);

    // ProductGroup data survived round-trip
    if let Some(ProductGroupData::Textile(td)) = &back.product_group_data {
        assert_eq!(td.fibre_composition.len(), 2);
        assert_eq!(td.country_of_origin, "BD");
        assert_eq!(td.svhc_substances.as_ref().unwrap().len(), 1);
    } else {
        panic!("expected TextileData after round-trip");
    }
}

#[test]
fn textile_passport_to_aas_submodel() {
    let passport = make_textile_passport();
    let json = serde_json::to_value(&passport).unwrap();
    let submodel_id = format!("urn:odal-node:dpp:{}", passport.id);
    let submodel = map_dpp_to_aas_submodel(&submodel_id, &json);

    assert_eq!(submodel.id_short, "DigitalProductPassport");
    assert!(submodel.id.contains(&passport.id.to_string()));
    // Should have top-level elements for each passport field
    assert!(!submodel.submodel_elements.is_empty());
    // Verify it round-trips through JSON
    let aas_json = serde_json::to_value(&submodel).unwrap();
    assert_eq!(
        aas_json["idShort"].as_str().unwrap(),
        "DigitalProductPassport"
    );
}

#[test]
fn gs1_digital_link_parsing_for_textile() {
    // Simulate a GS1 Digital Link URL for a textile product
    let url = "https://id.gs1.org/01/04012345678901/21/LOT-2026-T-0451";
    let link = DigitalLink::parse(url).expect("should parse valid GS1 Digital Link");

    assert_eq!(
        link.gtin().expect("a GTIN-keyed link").as_str(),
        "04012345678901"
    );
    // Serial number (AI 21) captures the lot identifier
    assert_eq!(link.serial(), Some("LOT-2026-T-0451"));

    // Build round-trips correctly
    let rebuilt = link.build();
    assert!(rebuilt.contains("04012345678901"));
}

#[test]
fn credential_issuance_and_audience_filtering() {
    let passport = make_textile_passport();

    // Extract just the product group data as a flat JSON for access filtering
    let product_group_json =
        serde_json::to_value(passport.product_group_data.as_ref().unwrap()).unwrap();
    // For the access policy engine, we need the inner textile fields
    let textile_fields = match &product_group_json {
        serde_json::Value::Object(map) => {
            // ProductGroupData::Textile serialises with a tag; grab the inner object
            map.get("Textile")
                .cloned()
                .unwrap_or(product_group_json.clone())
        }
        _ => product_group_json.clone(),
    };

    let policy = ProductGroupAccessPolicy::for_schema_version("textile", "1.2.0")
        .expect("textile in catalog");

    // ── Public audience ────────────────────────────────────────────────────
    let public_decision = filter_by_classes_in_scope(
        &textile_fields,
        &policy,
        DisclosureSet::PUBLIC,
        DocumentScope::ProductGroupData,
    );
    // The public audience must NOT see restricted fields
    assert!(
        public_decision
            .filtered_data
            .get("svhcSubstances")
            .is_none(),
        "the public audience should not see SVHC data"
    );
    assert!(
        public_decision
            .filtered_data
            .get("disassemblyInstructions")
            .is_none(),
        "the public audience should not see disassembly instructions"
    );
    // The public audience MUST see basic fields
    assert!(
        public_decision
            .filtered_data
            .get("fibreComposition")
            .is_some(),
        "the public audience must see fibre composition"
    );

    // ── Legitimate interest (via VC) ───────────────────────────────────────
    let subject = DppCredentialSubject {
        id: "did:web:repair-shop.example.com".into(),
        name: "GreenFix Textile Repair".into(),
        role: CredentialRole::AuthorisedRepairer,
        country: "DE".into(),
        product_groups: vec!["textile".into()],
        product_categories: vec![],
        passports: vec![],
    };
    let credential = CredentialBuilder::new("did:web:authority.example.com".into(), subject)
        .expires_in_days(365)
        .build();

    // Verify the credential
    let result = verify_credential_claims(&credential, Some("textile"), &[], Utc::now());
    assert!(result.is_valid(), "credential should be valid");

    // A repairer reads the restricted classes of a textile
    if let dpp_vc::credential::VerificationResult::Valid { role, .. } = &result {
        let classes = ProductGroup::Textile.classes_for(role);
        assert_eq!(classes, POINTS_2_AND_4);

        let pro_decision = filter_by_classes_in_scope(
            &textile_fields,
            &policy,
            classes,
            DocumentScope::ProductGroupData,
        );
        // Professional MUST see SVHC and disassembly data
        assert!(
            pro_decision.filtered_data.get("svhcSubstances").is_some(),
            "legitimate interest must see SVHC data"
        );
        assert!(
            pro_decision
                .filtered_data
                .get("disassemblyInstructions")
                .is_some(),
            "legitimate interest must see disassembly instructions"
        );
    } else {
        panic!("expected Valid result from credential verification");
    }
}

#[test]
fn expired_credential_denied_access() {
    let subject = DppCredentialSubject {
        id: "did:web:expired-shop.example.com".into(),
        name: "Expired Repair Co".into(),
        role: CredentialRole::AuthorisedRepairer,
        country: "FR".into(),
        product_groups: vec!["textile".into()],
        product_categories: vec![],
        passports: vec![],
    };
    let mut credential =
        CredentialBuilder::new("did:web:authority.example.com".into(), subject).build();
    // Force expiration in the past
    credential.valid_until = Utc::now() - chrono::Duration::hours(1);

    let result = verify_credential_claims(&credential, Some("textile"), &[], Utc::now());
    assert!(
        matches!(
            result,
            dpp_vc::credential::VerificationResult::Expired { .. }
        ),
        "expired credential must be rejected"
    );
}

#[test]
fn wrong_product_group_credential_out_of_scope() {
    let subject = DppCredentialSubject {
        id: "did:web:battery-shop.example.com".into(),
        name: "BatteryFix Ltd".into(),
        role: CredentialRole::Recycler,
        country: "NL".into(),
        product_groups: vec!["battery".into()],
        product_categories: vec![],
        passports: vec![],
    };
    let credential =
        CredentialBuilder::new("did:web:authority.example.com".into(), subject).build();

    // Attempt to use a battery credential for textile data
    let result = verify_credential_claims(&credential, Some("textile"), &[], Utc::now());
    assert!(
        matches!(
            result,
            dpp_vc::credential::VerificationResult::OutOfScope { .. }
        ),
        "battery credential must not grant textile access"
    );
}
