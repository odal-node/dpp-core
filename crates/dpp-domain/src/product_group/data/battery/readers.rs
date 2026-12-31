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
/// The readers of (a) and the authorities read the whole of point 2. [`Disclosure::Restricted`]
/// stands for it and has its four letters in it, which are classes of their own, because the
/// implementing act of Article 77(9) can tell the readers apart by them.
///
/// So no role reads points 2 and 4 together. A purchaser who is a repairer too has a credential
/// for each. The article names no distributor and no customs authority, and a role this library
/// does not know is not in it either. They see what everybody sees.
///
/// Point (b) is about one battery. Which one is not in a role: a purchaser's credential names
/// its passports, and is checked before anybody asks this table
/// ([`CredentialRole::is_for_named_passports`]).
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
