//! The sets of classes the tests ask for.

use crate::disclosure::{Disclosure, DisclosureSet};

/// Points 1, 2 and 3 of Annex XIII: what an authority reads.
pub(crate) const POINTS_2_AND_3: DisclosureSet =
    DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Conformity]);

/// Points 1, 2 and 4 of Annex XIII: what a legitimate interest reads.
pub(crate) const POINTS_2_AND_4: DisclosureSet =
    DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Individual]);

/// Every set there can be, for what holds whoever reads: a table can change, and none of them
/// may show more than its classes.
pub(crate) fn every_set() -> Vec<DisclosureSet> {
    let beside_public = [
        Disclosure::Restricted,
        Disclosure::Conformity,
        Disclosure::Individual,
    ];
    (0..1 << beside_public.len())
        .map(|chosen: usize| {
            let classes: Vec<_> = beside_public
                .iter()
                .enumerate()
                .filter(|(place, _)| chosen & (1 << place) != 0)
                .map(|(_, class)| *class)
                .collect();
            DisclosureSet::of(&classes)
        })
        .collect()
}
