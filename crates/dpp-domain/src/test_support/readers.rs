//! Every role, and the sets of classes the tests ask for.

use crate::disclosure::{CredentialRole, Disclosure, DisclosureSet};
use crate::product_group::ProductGroup;

/// Points 1, 2 and 3 of Annex XIII: what an authority reads.
pub(crate) const POINTS_2_AND_3: DisclosureSet =
    DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Conformity]);

/// Points 1, 2 and 4 of Annex XIII: what a business reads of a product whose act names no
/// readers yet. No reader of a battery passport has this set.
pub(crate) const POINTS_2_AND_4: DisclosureSet =
    DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Individual]);

/// Every role, with one made-up name for the open one.
pub(crate) fn every_role() -> Vec<CredentialRole> {
    use CredentialRole as Role;
    let roles = vec![
        Role::AuthorisedRepairer,
        Role::Recycler,
        Role::Remanufacturer,
        Role::PreparerForReuse,
        Role::Purchaser,
        Role::PurchaserRepresentative,
        Role::Distributor,
        Role::MarketSurveillanceAuthority,
        Role::CustomsAuthority,
        Role::NotifiedBody,
        Role::Custom("auditor".into()),
    ];
    // A new role stops the build here, and belongs in the list above.
    for role in &roles {
        match role {
            Role::AuthorisedRepairer
            | Role::Recycler
            | Role::Remanufacturer
            | Role::PreparerForReuse
            | Role::Purchaser
            | Role::PurchaserRepresentative
            | Role::Distributor
            | Role::MarketSurveillanceAuthority
            | Role::CustomsAuthority
            | Role::NotifiedBody
            | Role::Custom(_) => {}
        }
    }
    roles
}

/// Each set some reader of a passport of `group` has, the public one included.
pub(crate) fn reader_sets(group: &ProductGroup) -> Vec<DisclosureSet> {
    let mut sets = vec![DisclosureSet::PUBLIC];
    for set in every_role().iter().map(|role| group.classes_for(role)) {
        if !sets.contains(&set) {
            sets.push(set);
        }
    }
    sets
}

/// Every set there can be, for what holds whoever reads: a table can change, and none of them
/// may show more than its classes.
pub(crate) fn every_set() -> Vec<DisclosureSet> {
    let beside_public = [
        Disclosure::Restricted,
        Disclosure::Composition,
        Disclosure::Parts,
        Disclosure::Dismantling,
        Disclosure::Safety,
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
