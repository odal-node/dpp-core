//! The set of classes a view shows, its name, and the comparison of two classes.

use super::super::*;
use crate::credential::{PassportCredential, PassportCredentialSubject};
use serde_json::Value;

const CLASSES: [Disclosure; 4] = [
    Disclosure::Public,
    Disclosure::Restricted,
    Disclosure::Conformity,
    Disclosure::Individual,
];

/// A lookup asks in the order a map hands out its rules, which is another one each time.
#[test]
fn the_more_restrictive_class_does_not_depend_on_who_is_asked() {
    for a in CLASSES {
        for b in CLASSES {
            assert_eq!(a.most_restrictive(b), b.most_restrictive(a), "{a:?} {b:?}");
        }
        assert_eq!(a.most_restrictive(a), a);
    }
}

#[test]
fn every_set_holds_the_public_class_and_what_it_was_given() {
    for given in CLASSES {
        let set = DisclosureSet::of(&[given]);
        for class in CLASSES {
            let expected = class == given || class == Disclosure::Public;
            assert_eq!(set.contains(class), expected, "{set:?} {class:?}");
        }
    }
    assert_eq!(DisclosureSet::of(&[]), DisclosureSet::PUBLIC);
}

/// The key names the *data*, not the asker. This is the property that lets a
/// stored signature survive an act naming other readers, so it is asserted
/// literally rather than round-tripped.
#[test]
fn a_key_names_classes_and_never_a_reader() {
    use Disclosure::{Conformity, Individual, Restricted};
    for (classes, key) in [
        (&[][..], "public"),
        (&[Restricted], "public+restricted"),
        (&[Individual], "public+individual"),
        (&[Restricted, Conformity], "public+restricted+conformity"),
        (&[Restricted, Individual], "public+restricted+individual"),
    ] {
        assert_eq!(DisclosureSet::of(classes).key(), key);
    }
}

/// Two nodes handed the same classes in another order must name the view alike, or it is signed
/// under two names.
#[test]
fn a_key_does_not_depend_on_the_order_of_the_classes() {
    let forward = DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Individual]);
    let reversed = DisclosureSet::of(&[
        Disclosure::Individual,
        Disclosure::Restricted,
        Disclosure::Public,
        Disclosure::Restricted,
    ]);
    assert_eq!(forward, reversed);
    assert_eq!(forward.key(), reversed.key());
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
