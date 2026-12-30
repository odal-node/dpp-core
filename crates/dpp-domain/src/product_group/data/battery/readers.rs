//! Who reads what in a battery passport.

use crate::disclosure::{CredentialRole, Disclosure, DisclosureSet};

/// The classes a reader with `role` sees of a battery passport.
///
/// Article 77(2) of Regulation (EU) 2023/1542 gives points 2 and 3 of Annex XIII to notified
/// bodies, market surveillance authorities and the Commission. It gives points 2 and 4 to
/// persons with a legitimate interest, and its third subparagraph says in what:
///
/// - **(a)** the dismantling and the composition of the **model**, which is point 2, for
///   repairers, remanufacturers, second-life operators and recyclers;
/// - **(b)** the **individual battery**, which is point 4, for its purchaser and whoever acts
///   on the purchaser's behalf.
///
/// So nobody reads points 2 and 4 together. It names no distributor and no customs authority,
/// and a role this library does not know is not in it either. They see what everybody sees.
pub(in crate::product_group) const fn classes_for(role: &CredentialRole) -> DisclosureSet {
    match role {
        CredentialRole::AuthorisedRepairer
        | CredentialRole::Remanufacturer
        | CredentialRole::PreparerForReuse
        | CredentialRole::Recycler => DisclosureSet::of(&[Disclosure::Restricted]),
        CredentialRole::Purchaser | CredentialRole::PurchaserRepresentative => {
            DisclosureSet::of(&[Disclosure::Individual])
        }
        CredentialRole::MarketSurveillanceAuthority | CredentialRole::NotifiedBody => {
            DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Conformity])
        }
        CredentialRole::Distributor
        | CredentialRole::CustomsAuthority
        | CredentialRole::Custom(_) => DisclosureSet::PUBLIC,
    }
}
