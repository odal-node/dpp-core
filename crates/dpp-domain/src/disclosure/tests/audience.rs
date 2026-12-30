//! The disclosure lattice: which audience reaches which Annex XIII points.

use super::super::*;
use crate::credential::{PassportCredential, PassportCredentialSubject};
use serde_json::Value;

#[test]
fn authorities_do_not_see_individual_item_data() {
    // Art. 77(2)(b) assigns notified bodies, market surveillance and the
    // Commission Annex XIII points 2 and 3 — not point 4. This is the case
    // an ordinal tier cannot express, and the reason the model changed.
    assert!(!Audience::Authority.may_see(Disclosure::Individual));
    assert!(Audience::LegitimateInterest.may_see(Disclosure::Individual));
}

#[test]
fn legitimate_interest_does_not_see_conformity_evidence() {
    // Point 3 (test reports) is authority-only under Art. 77(2)(b).
    assert!(!Audience::LegitimateInterest.may_see(Disclosure::Conformity));
    assert!(Audience::Authority.may_see(Disclosure::Conformity));
}

/// A lookup asks in the order a map hands out its rules, which is another one each time.
#[test]
fn the_more_restrictive_class_does_not_depend_on_who_is_asked() {
    let classes = [
        Disclosure::Public,
        Disclosure::Restricted,
        Disclosure::Conformity,
        Disclosure::Individual,
    ];
    for a in classes {
        for b in classes {
            assert_eq!(a.most_restrictive(b), b.most_restrictive(a), "{a:?} {b:?}");
        }
        assert_eq!(a.most_restrictive(a), a);
    }
}

/// What a view for each audience is signed under.
#[test]
fn each_audience_has_its_set() {
    for (audience, key) in [
        (Audience::Public, "public"),
        (Audience::LegitimateInterest, "public+restricted+individual"),
        (Audience::Authority, "public+restricted+conformity"),
    ] {
        assert_eq!(audience.disclosure_set().key(), key);
    }
}

#[test]
fn neither_non_public_audience_contains_the_other() {
    // The defining property of a lattice: if either audience were a superset
    // of the other, an ordinal ranking would suffice and this type would be
    // unnecessary. Each sees something the other does not.
    let all = [
        Disclosure::Public,
        Disclosure::Restricted,
        Disclosure::Conformity,
        Disclosure::Individual,
    ];
    let authority_only = all
        .iter()
        .any(|d| Audience::Authority.may_see(*d) && !Audience::LegitimateInterest.may_see(*d));
    let interest_only = all
        .iter()
        .any(|d| Audience::LegitimateInterest.may_see(*d) && !Audience::Authority.may_see(*d));
    assert!(authority_only && interest_only);
}

#[test]
fn point_two_is_shared_and_public_is_universal() {
    for audience in [
        Audience::Public,
        Audience::LegitimateInterest,
        Audience::Authority,
    ] {
        assert!(audience.may_see(Disclosure::Public));
    }
    // Annex XIII point 2 goes to both non-public audiences.
    assert!(Audience::LegitimateInterest.may_see(Disclosure::Restricted));
    assert!(Audience::Authority.may_see(Disclosure::Restricted));
    assert!(!Audience::Public.may_see(Disclosure::Restricted));
}

#[test]
fn public_sees_nothing_restricted() {
    for class in [
        Disclosure::Restricted,
        Disclosure::Conformity,
        Disclosure::Individual,
    ] {
        assert!(!Audience::Public.may_see(class));
    }
}

#[test]
fn new_passport_credential_guarantees_vc_base_context_and_type() {
    let vc = PassportCredential::new(
        "did:web:issuer.example.com".into(),
        PassportCredentialSubject {
            id: "urn:uuid:00000000-0000-0000-0000-000000000000".into(),
            payload_hash: "deadbeef".into(),
        },
    );
    // VCDM v2 requires the base context to be the first @context entry.
    assert_eq!(
        vc.context.first().and_then(Value::as_str),
        Some(PassportCredential::VC_BASE_CONTEXT)
    );
    assert!(
        vc.credential_type
            .contains(&"VerifiableCredential".to_string())
    );
    assert!(vc.id.starts_with("urn:uuid:"));
}
