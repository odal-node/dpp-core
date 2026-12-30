//! What a role attests, how a credential writes it, and who may issue it.

use super::super::*;
use crate::test_support::every_role;

/// A credential that was issued is read back by its role's written name.
#[test]
fn a_role_is_written_under_its_name() {
    let written: Vec<String> = every_role()
        .iter()
        .map(|role| serde_json::to_string(role).expect("a role is JSON"))
        .collect();
    assert_eq!(
        written,
        [
            r#""authorised_repairer""#,
            r#""recycler""#,
            r#""remanufacturer""#,
            r#""preparer_for_reuse""#,
            r#""purchaser""#,
            r#""purchaser_representative""#,
            r#""distributor""#,
            r#""market_surveillance_authority""#,
            r#""customs_authority""#,
            r#""notified_body""#,
            r#"{"custom":"auditor"}"#,
        ]
    );
    for (role, text) in every_role().iter().zip(&written) {
        assert_eq!(
            &serde_json::from_str::<CredentialRole>(text).expect("a role"),
            role
        );
    }
}

/// Only an issuer that is trusted with authorities may attest one.
#[test]
fn an_authority_is_attested_as_one() {
    for role in every_role() {
        let expected = match role {
            CredentialRole::MarketSurveillanceAuthority
            | CredentialRole::CustomsAuthority
            | CredentialRole::NotifiedBody => Audience::Authority,
            _ => Audience::LegitimateInterest,
        };
        assert_eq!(role.audience(), expected, "{role:?}");
    }
}

/// Whoever bought a product bought that one. No other role is about a single product.
#[test]
fn only_the_roles_of_a_purchaser_are_for_named_passports() {
    let named: Vec<_> = every_role()
        .into_iter()
        .filter(CredentialRole::is_for_named_passports)
        .collect();
    assert_eq!(
        named,
        [
            CredentialRole::Purchaser,
            CredentialRole::PurchaserRepresentative
        ]
    );
}
