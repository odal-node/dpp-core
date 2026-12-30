//! Which passports a credential is good for. Whoever bought one product may not read about
//! another, however alike the two are.

use chrono::Utc;
use dpp_domain::{PassportId, passport_iri};
use serde_json::json;

use super::super::*;
use super::common::sample_subject;

/// A credential for a battery of light means of transport, for these passports.
fn credential(role: CredentialRole, passports: &[PassportId]) -> DppAccessCredential {
    let subject = DppCredentialSubject {
        role,
        product_groups: vec!["battery".into()],
        product_categories: vec!["lmt".into()],
        passports: passports.to_vec(),
        ..sample_subject()
    };
    CredentialBuilder::new("did:web:authority.example.com".into(), subject).build()
}

/// Whether the credential is good for the passport with these ids, whose group and category it
/// covers. Each of the four verifiers is asked, and what is not valid is out of scope.
fn opens(credential: &DppAccessCredential, passport_ids: &[PassportId]) -> bool {
    let (group, category, now) = (Some("battery"), Some("lmt"), Utc::now());
    let trusted = StaticTrustedIssuers::single(credential.issuer.clone());
    let answers = [
        verify_credential_claims(credential, group, passport_ids, now),
        verify_credential_with_revocation(credential, group, passport_ids, now, None),
        verify_credential_claims_with_trust(
            credential,
            group,
            category,
            passport_ids,
            now,
            &trusted,
        ),
        verify_credential_with_revocation_and_trust(
            credential,
            group,
            category,
            passport_ids,
            now,
            None,
            &trusted,
        ),
    ];
    for answer in &answers {
        assert_eq!(answer, &answers[0]);
        assert!(
            matches!(
                answer,
                VerificationResult::Valid { .. } | VerificationResult::OutOfScope { .. }
            ),
            "{answer:?}"
        );
    }
    answers[0].is_valid()
}

const PURCHASERS: [CredentialRole; 2] = [
    CredentialRole::Purchaser,
    CredentialRole::PurchaserRepresentative,
];

#[test]
fn a_purchaser_opens_the_passport_they_bought_and_no_other() {
    let (bought, too, other) = (PassportId::new(), PassportId::new(), PassportId::new());
    for role in PURCHASERS {
        let credential = credential(role, &[bought, too]);
        assert!(opens(&credential, &[bought]));
        assert!(opens(&credential, &[too]));
        assert!(!opens(&credential, &[other]));
        assert!(!opens(&credential, &[]), "nobody said which passport");
    }
}

#[test]
fn a_purchaser_whose_credential_names_no_passport_opens_none() {
    for role in PURCHASERS {
        let credential = credential(role, &[]);
        assert!(!opens(&credential, &[PassportId::new()]));
        assert!(!opens(&credential, &[]));
    }
}

/// A correction makes a new passport with a new id. The purchaser bought the same battery.
#[test]
fn a_purchaser_opens_the_passport_that_replaces_the_one_they_bought() {
    let (first, second, third) = (PassportId::new(), PassportId::new(), PassportId::new());
    let before = credential(CredentialRole::Purchaser, &[first]);
    assert!(opens(&before, &[third, second, first]));
    assert!(!opens(&before, &[third, second]), "the chain is not whole");

    let after = credential(CredentialRole::Purchaser, &[third]);
    assert!(!opens(&after, &[first]), "the third does not replace it");
}

/// Any other role covers every passport of its groups, until its issuer names some.
#[test]
fn another_role_is_limited_to_passports_only_where_it_names_some() {
    let (named, other) = (PassportId::new(), PassportId::new());
    for role in [
        CredentialRole::AuthorisedRepairer,
        CredentialRole::MarketSurveillanceAuthority,
        CredentialRole::Custom("auditor".into()),
    ] {
        let everything = credential(role.clone(), &[]);
        assert!(opens(&everything, &[other]));
        assert!(opens(&everything, &[]));

        let limited = credential(role, &[named]);
        assert!(opens(&limited, &[named]));
        assert!(!opens(&limited, &[other]));
        assert!(!opens(&limited, &[]));
    }
}

/// The credential names a passport the way every other document does, as an IRI and to a reader
/// of linked data as a thing and not a text. One issued before it could name any is still read.
#[test]
fn a_passport_is_named_by_its_iri() {
    let passport = PassportId::new();
    let named = credential(CredentialRole::Purchaser, &[passport]);
    let mut written = serde_json::to_value(&named).unwrap();
    assert_eq!(
        written["credentialSubject"]["passports"],
        json!([passport_iri(passport)])
    );
    assert_eq!(
        written["@context"][1]["passports"],
        json!({ "@id": "dpp:passports", "@type": "@id" })
    );
    assert_eq!(
        serde_json::from_value::<DppAccessCredential>(written.clone()).unwrap(),
        named
    );

    let bare = passport.to_string();
    for other in [
        bare.clone(),
        format!("{{{bare}}}"),
        bare.replace('-', ""),
        format!("URN:UUID:{bare}"),
        format!("urn:uuid:{}", bare.to_uppercase()),
        format!("urn:uuid:urn:uuid:{bare}"),
        "urn:uuid:not-a-passport".to_owned(),
        String::new(),
    ] {
        // One that is right does not carry the other.
        written["credentialSubject"]["passports"] = json!([passport_iri(passport), other]);
        assert!(
            serde_json::from_value::<DppAccessCredential>(written.clone()).is_err(),
            "{other}"
        );
    }

    let subject = written["credentialSubject"].as_object_mut().unwrap();
    subject.remove("passports");
    let before: DppAccessCredential = serde_json::from_value(written).unwrap();
    assert_eq!(before.credential_subject.passports, []);
    let unnamed = serde_json::to_value(&before.credential_subject).unwrap();
    assert!(unnamed.get("passports").is_none());
}
