//! The set of classes a view shows, and its name.

use super::super::*;

const CLASSES: [Disclosure; 4] = [
    Disclosure::Public,
    Disclosure::Restricted,
    Disclosure::Conformity,
    Disclosure::Individual,
];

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
