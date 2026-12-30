//! Every role, and the sets of classes the tests ask for.

use dpp_domain::{CredentialRole, Disclosure, DisclosureSet, ProductGroup};

/// Points 1, 2 and 3 of Annex XIII: what an authority reads.
pub const POINTS_2_AND_3: DisclosureSet =
    DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Conformity]);

/// Points 1, 2 and 4 of Annex XIII: what a business reads of a product whose act names no
/// readers yet. No reader of a battery passport has this set.
pub const POINTS_2_AND_4: DisclosureSet =
    DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Individual]);

/// Every role, with one made-up name for the open one.
#[must_use]
pub fn every_role() -> Vec<CredentialRole> {
    vec![
        CredentialRole::AuthorisedRepairer,
        CredentialRole::Recycler,
        CredentialRole::Remanufacturer,
        CredentialRole::PreparerForReuse,
        CredentialRole::Purchaser,
        CredentialRole::PurchaserRepresentative,
        CredentialRole::Distributor,
        CredentialRole::MarketSurveillanceAuthority,
        CredentialRole::CustomsAuthority,
        CredentialRole::NotifiedBody,
        CredentialRole::Custom("auditor".into()),
    ]
}

/// Each set some reader of a passport of `group` has, the public one included.
#[must_use]
pub fn reader_sets(group: &ProductGroup) -> Vec<DisclosureSet> {
    let mut sets = vec![DisclosureSet::PUBLIC];
    for set in every_role().iter().map(|role| group.classes_for(role)) {
        if !sets.contains(&set) {
            sets.push(set);
        }
    }
    sets
}
