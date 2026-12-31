//! The set of classes a view shows, its name, and the comparison of two classes.

use super::super::*;
use crate::credential::{PassportCredential, PassportCredentialSubject};
use crate::test_support::every_set;
use serde_json::Value;

const CLASSES: [Disclosure; 8] = [
    Disclosure::Public,
    Disclosure::Restricted,
    Disclosure::Composition,
    Disclosure::Parts,
    Disclosure::Dismantling,
    Disclosure::Safety,
    Disclosure::Conformity,
    Disclosure::Individual,
];

/// The letters of point 2 of Annex XIII, (a) to (d).
const PARTS_OF_POINT_2: [Disclosure; 4] = [
    Disclosure::Composition,
    Disclosure::Parts,
    Disclosure::Dismantling,
    Disclosure::Safety,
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

/// An act can give one reader the composition and another the parts. A field that is both is then
/// for whoever reads both, and for nobody who reads one.
#[test]
fn two_parts_of_point_2_together_are_the_whole_of_it() {
    for a in PARTS_OF_POINT_2 {
        assert_eq!(a.most_restrictive(Disclosure::Public), a);
        for stricter in [
            Disclosure::Restricted,
            Disclosure::Conformity,
            Disclosure::Individual,
        ] {
            assert_eq!(a.most_restrictive(stricter), stricter, "{a:?}");
        }
        for b in PARTS_OF_POINT_2.into_iter().filter(|b| *b != a) {
            assert_eq!(a.most_restrictive(b), Disclosure::Restricted, "{a:?} {b:?}");
        }
    }
}

/// Whichever of two classes is kept, no set shows it that hides one of the two. `Individual`
/// beside another class is the exception, and a policy refuses a schema that needs it.
#[test]
fn the_more_restrictive_class_is_shown_only_where_both_are() {
    for a in CLASSES {
        for b in CLASSES {
            if (a == Disclosure::Individual) != (b == Disclosure::Individual) {
                continue;
            }
            // Conformity evidence is for authorities, and every authority reads point 2.
            let sets = every_set().into_iter().filter(|set| {
                !set.contains(Disclosure::Conformity) || set.contains(Disclosure::Restricted)
            });
            for set in sets.filter(|set| set.contains(a.most_restrictive(b))) {
                assert!(set.contains(a) && set.contains(b), "{set:?}: {a:?} {b:?}");
            }
        }
    }
}

#[test]
fn every_set_holds_the_public_class_and_what_it_was_given() {
    for given in CLASSES {
        let set = DisclosureSet::of(&[given]);
        for class in CLASSES {
            let in_the_whole = given == Disclosure::Restricted && PARTS_OF_POINT_2.contains(&class);
            let expected = class == given || class == Disclosure::Public || in_the_whole;
            assert_eq!(set.contains(class), expected, "{set:?} {class:?}");
        }
    }
    assert_eq!(DisclosureSet::of(&[]), DisclosureSet::PUBLIC);
}

/// A field that is only said to be restricted can belong to any part. So it is not shown to a
/// reader of all four, who was given each by its name.
#[test]
fn the_four_parts_do_not_open_what_is_only_restricted() {
    let parts = DisclosureSet::of(&PARTS_OF_POINT_2);
    assert!(!parts.contains(Disclosure::Restricted));
    assert_ne!(parts, DisclosureSet::of(&[Disclosure::Restricted]));
}

/// The key names the *data*, not the asker. This is the property that lets a
/// stored signature survive an act naming other readers, so it is asserted
/// literally rather than round-tripped.
#[test]
fn a_key_names_classes_and_never_a_reader() {
    use Disclosure::{Composition, Conformity, Dismantling, Individual, Parts, Restricted, Safety};
    for (classes, key) in [
        (&[][..], "public"),
        (&[Restricted], "public+restricted"),
        (&[Individual], "public+individual"),
        (&[Restricted, Conformity], "public+restricted+conformity"),
        (&[Restricted, Individual], "public+restricted+individual"),
        // What a recycler could be given by an act that leaves out the parts.
        (
            &[Safety, Dismantling, Composition],
            "public+composition+dismantling+safety",
        ),
        (&[Parts, Conformity], "public+parts+conformity"),
        // The whole has its parts in it, so one view does not get two names.
        (&[Parts, Restricted, Safety], "public+restricted"),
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
