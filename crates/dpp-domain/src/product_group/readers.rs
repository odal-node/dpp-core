//! Who reads what, for a product group whose act has not said so.

use crate::disclosure::{CredentialRole, Disclosure, DisclosureSet};

/// The classes a reader with `role` sees of a product whose act names no readers yet.
///
/// Regulation (EU) 2024/1781 leaves the readers to the act of each product group
/// (Art. 9(2)(f), Art. 10(1)(g)). Until a group has one, the operator who gives out a
/// credential decides, and it opens what is not evidence of conformity to a business and that
/// evidence to an authority. A purchaser has a role because the Battery Regulation names one.
/// No other act does, so they see what everybody sees.
pub(super) const fn until_an_act_says(role: &CredentialRole) -> DisclosureSet {
    match role {
        CredentialRole::AuthorisedRepairer
        | CredentialRole::Recycler
        | CredentialRole::Remanufacturer
        | CredentialRole::PreparerForReuse
        | CredentialRole::Distributor
        | CredentialRole::Custom(_) => {
            DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Individual])
        }
        CredentialRole::MarketSurveillanceAuthority
        | CredentialRole::CustomsAuthority
        | CredentialRole::NotifiedBody => {
            DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Conformity])
        }
        CredentialRole::Purchaser | CredentialRole::PurchaserRepresentative => {
            DisclosureSet::PUBLIC
        }
    }
}
