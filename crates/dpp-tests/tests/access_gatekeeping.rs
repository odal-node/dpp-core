//! Integration test: audience gatekeeping.
//!
//! Exercises the full credential → policy → data-filtering pipeline
//! that protects DPP data behind a reader's role.
//!
//! 1. Build a textile DPP JSON payload with fields across all disclosure classes.
//! 2. Create credentials for a business and for an authority.
//! 3. Verify each credential and apply the ProductGroupAccessPolicy.
//! 4. Assert that each reader sees only the fields they are allowed to see.
//! 5. Test edge cases: expired credentials, wrong-product group credentials,
//!    custom policies, and authority access.

use chrono::Utc;
use dpp_domain::access::{DocumentScope, ProductGroupAccessPolicy, filter_by_classes_in_scope};
use dpp_domain::{Disclosure, DisclosureSet, ProductGroup};
use dpp_tests::fixtures::{POINTS_2_AND_3, POINTS_2_AND_4, make_subject};

/// Every case here filters a **bare textile payload** — a document already
/// inside `productGroupData`, which is the second of the two passes the resolver
/// makes. Said explicitly: a payload filtered as an envelope would have none of
/// the product group's classes applied and would serve every restricted field.
fn filter_by_classes(
    data: &serde_json::Value,
    policy: &ProductGroupAccessPolicy,
    classes: DisclosureSet,
) -> dpp_domain::access::PolicyDecision {
    filter_by_classes_in_scope(data, policy, classes, DocumentScope::ProductGroupData)
}

use dpp_vc::credential::{
    CredentialBuilder, CredentialRole, CredentialStatus, VerificationResult,
    verify_credential_claims,
};
use serde_json::json;

/// Build a realistic textile JSON payload spanning all disclosure classes.
fn sample_textile_payload() -> serde_json::Value {
    json!({
        // ── Public fields ──
        "fibreComposition": [
            { "fibre": "cotton", "pct": 70.0 },
            { "fibre": "recycled_polyester", "pct": 30.0 }
        ],
        "countryOfOrigin": "BD",
        "careInstructions": "Machine wash 30°C",
        "carbonFootprintKgCo2e": 8.5,
        "durabilityScore": 7.5,
        "waterUseLitres": 2700.0,
        "recycledContentPct": 30.0,

        // ── Restricted fields (repairer/recycler access) ──
        "svhcSubstances": [
            { "casNumber": "80-05-7", "substanceName": "Bisphenol A", "concentrationPct": 0.15 }
        ],
        "disassemblyInstructions": "Remove buttons, separate layers by colour group",
        "sparePartsAvailable": true,

        // ── Conformity fields (market surveillance) ──
        "jwsSignature": "a signature",
        "complianceReport": {
            "status": "compliant",
            "auditor": "TÜV SÜD",
            "auditDate": "2026-01-15"
        },
        "auditHistory": [
            { "date": "2025-12-01", "result": "pass" },
            { "date": "2026-01-15", "result": "pass" }
        ],
        "supplyChainTrace": {
            "rawMaterialSupplier": "IndoCotton Ltd",
            "spinningMill": "BanglaThread Co"
        }
    })
}

// ─── Audience access tests ───────────────────────────────────────────────

#[test]
fn public_tier_sees_only_public_fields() {
    let data = sample_textile_payload();
    let policy = ProductGroupAccessPolicy::for_schema_version("textile", "1.2.0")
        .expect("textile in catalog");

    let decision = filter_by_classes(&data, &policy, DisclosureSet::PUBLIC);

    // Public fields present
    assert!(decision.filtered_data.get("fibreComposition").is_some());
    assert!(decision.filtered_data.get("countryOfOrigin").is_some());
    assert!(decision.filtered_data.get("careInstructions").is_some());
    assert!(
        decision
            .filtered_data
            .get("carbonFootprintKgCo2e")
            .is_some()
    );
    assert!(decision.filtered_data.get("durabilityScore").is_some());

    // Professional fields redacted
    assert!(decision.filtered_data.get("svhcSubstances").is_none());
    assert!(
        decision
            .filtered_data
            .get("disassemblyInstructions")
            .is_none()
    );
    assert!(decision.filtered_data.get("sparePartsAvailable").is_none());

    // Confidential fields redacted
    assert!(decision.filtered_data.get("jwsSignature").is_none());
    assert!(decision.filtered_data.get("complianceReport").is_none());
    assert!(decision.filtered_data.get("auditHistory").is_none());
    assert!(decision.filtered_data.get("supplyChainTrace").is_none());

    // Redacted field list correct
    assert!(
        decision
            .redacted_fields
            .contains(&"svhcSubstances".to_string())
    );
    assert!(
        decision
            .redacted_fields
            .contains(&"jwsSignature".to_string())
    );
    assert!(
        decision
            .redacted_fields
            .contains(&"complianceReport".to_string())
    );
}

#[test]
fn professional_tier_via_repairer_credential() {
    let data = sample_textile_payload();
    let policy = ProductGroupAccessPolicy::for_schema_version("textile", "1.2.0")
        .expect("textile in catalog");

    // Issue a credential to a repairer
    let subject = make_subject(
        "did:web:greenfix.example.com",
        "GreenFix Repair",
        CredentialRole::AuthorisedRepairer,
        vec!["textile".into()],
    );
    let credential = CredentialBuilder::new("did:web:textile-authority.eu".into(), subject)
        .expires_in_days(180)
        .build();

    let result = verify_credential_claims(&credential, Some("textile"), &[], Utc::now());
    assert!(result.is_valid());

    if let VerificationResult::Valid {
        role, holder_did, ..
    } = &result
    {
        let classes = ProductGroup::Textile.classes_for(role);
        assert_eq!(classes, POINTS_2_AND_4);
        assert_eq!(*role, CredentialRole::AuthorisedRepairer);
        assert_eq!(holder_did, "did:web:greenfix.example.com");

        let decision = filter_by_classes(&data, &policy, classes);

        // Professional sees public + professional fields
        assert!(decision.filtered_data.get("fibreComposition").is_some());
        assert!(decision.filtered_data.get("svhcSubstances").is_some());
        assert!(
            decision
                .filtered_data
                .get("disassemblyInstructions")
                .is_some()
        );
        assert!(decision.filtered_data.get("sparePartsAvailable").is_some());

        // But NOT confidential
        assert!(decision.filtered_data.get("jwsSignature").is_none());
        assert!(decision.filtered_data.get("complianceReport").is_none());
        assert!(decision.filtered_data.get("auditHistory").is_none());
    }
}

#[test]
fn professional_tier_via_recycler_credential() {
    let subject = make_subject(
        "did:web:recyco.example.com",
        "RecyCo GmbH",
        CredentialRole::Recycler,
        vec!["textile".into()],
    );
    let credential = CredentialBuilder::new("did:web:textile-authority.eu".into(), subject)
        .expires_in_days(365)
        .build();

    let result = verify_credential_claims(&credential, Some("textile"), &[], Utc::now());
    assert!(result.is_valid());
    if let VerificationResult::Valid { role, .. } = result {
        assert_eq!(ProductGroup::Textile.classes_for(&role), POINTS_2_AND_4);
    }
}

#[test]
fn confidential_tier_via_market_surveillance_authority() {
    let data = sample_textile_payload();
    let policy = ProductGroupAccessPolicy::for_schema_version("textile", "1.2.0")
        .expect("textile in catalog");

    let subject = make_subject(
        "did:web:surveillance.europa.eu",
        "EU Market Surveillance Authority",
        CredentialRole::MarketSurveillanceAuthority,
        vec![], // empty = all product_groups
    );
    let credential = CredentialBuilder::new("did:web:ec.europa.eu".into(), subject)
        .expires_in_days(365)
        .with_status(CredentialStatus {
            id: "https://ec.europa.eu/status/1#42".into(),
            status_type: "BitstringStatusListEntry".into(),
            status_purpose: "revocation".into(),
            status_list_index: Some("42".into()),
            status_list_credential: Some("https://ec.europa.eu/status/1".into()),
        })
        .build();

    let result = verify_credential_claims(&credential, Some("textile"), &[], Utc::now());
    assert!(result.is_valid());

    if let VerificationResult::Valid { role, .. } = &result {
        let classes = ProductGroup::Textile.classes_for(role);
        assert_eq!(classes, POINTS_2_AND_3);
        assert_eq!(*role, CredentialRole::MarketSurveillanceAuthority);

        let decision = filter_by_classes(&data, &policy, classes);

        // Confidential sees EVERYTHING
        assert!(decision.redacted_fields.is_empty());
        assert!(decision.filtered_data.get("fibreComposition").is_some());
        assert!(decision.filtered_data.get("svhcSubstances").is_some());
        assert!(decision.filtered_data.get("jwsSignature").is_some());
        assert!(decision.filtered_data.get("complianceReport").is_some());
        assert!(decision.filtered_data.get("auditHistory").is_some());
        assert!(decision.filtered_data.get("supplyChainTrace").is_some());
    }
}

#[test]
fn customs_authority_gets_confidential_access() {
    let subject = make_subject(
        "did:web:customs.de",
        "German Customs",
        CredentialRole::CustomsAuthority,
        vec![],
    );
    let credential = CredentialBuilder::new("did:web:bafin.de".into(), subject).build();

    let result = verify_credential_claims(&credential, None, &[], Utc::now());
    if let VerificationResult::Valid { role, .. } = result {
        assert_eq!(ProductGroup::Textile.classes_for(&role), POINTS_2_AND_3);
    } else {
        panic!("customs authority credential should be valid");
    }
}

// ─── Edge cases ──────────────────────────────────────────────────────────

#[test]
fn expired_credential_denied() {
    let subject = make_subject(
        "did:web:expired.example.com",
        "Expired Co",
        CredentialRole::AuthorisedRepairer,
        vec!["textile".into()],
    );
    let mut credential =
        CredentialBuilder::new("did:web:authority.example.com".into(), subject).build();
    credential.valid_until = Utc::now() - chrono::Duration::hours(1);

    let result = verify_credential_claims(&credential, Some("textile"), &[], Utc::now());
    assert!(matches!(result, VerificationResult::Expired { .. }));
}

#[test]
fn wrong_product_group_credential_rejected() {
    let subject = make_subject(
        "did:web:battery-recycler.example.com",
        "Battery Recycler",
        CredentialRole::Recycler,
        vec!["battery".into()],
    );
    let credential =
        CredentialBuilder::new("did:web:authority.example.com".into(), subject).build();

    let result = verify_credential_claims(&credential, Some("textile"), &[], Utc::now());
    assert!(
        matches!(result, VerificationResult::OutOfScope { .. }),
        "battery-scoped credential must not work for textile"
    );
}

#[test]
fn custom_policy_restricts_additional_fields() {
    let data = sample_textile_payload();
    let mut policy = ProductGroupAccessPolicy::for_schema_version("textile", "1.2.0")
        .expect("textile in catalog");

    // Make durabilityScore restricted (stricter than default)
    policy
        .field_disclosure
        .insert("durabilityScore".into(), Disclosure::Restricted);

    let public_decision = filter_by_classes(&data, &policy, DisclosureSet::PUBLIC);
    assert!(
        public_decision
            .filtered_data
            .get("durabilityScore")
            .is_none(),
        "custom policy should restrict durabilityScore from the public audience"
    );
    assert!(
        public_decision
            .redacted_fields
            .contains(&"durabilityScore".to_string())
    );

    // Professional should still see it
    let pro_decision = filter_by_classes(&data, &policy, POINTS_2_AND_4);
    assert!(pro_decision.filtered_data.get("durabilityScore").is_some());
}
