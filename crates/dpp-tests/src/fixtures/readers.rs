//! The sets of classes the tests ask for.

use dpp_domain::{Disclosure, DisclosureSet};

/// Points 1, 2 and 3 of Annex XIII: what an authority reads.
pub const POINTS_2_AND_3: DisclosureSet =
    DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Conformity]);

/// Points 1, 2 and 4 of Annex XIII: what a legitimate interest reads.
pub const POINTS_2_AND_4: DisclosureSet =
    DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Individual]);
