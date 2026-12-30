//! [`CredentialRole`] — what the credential of a reader says they are.

use serde::{Deserialize, Serialize};

use super::Audience;

/// What the credential of a reader says they are.
///
/// It does not say what they may read. That depends on the product group too, and
/// [`ProductGroup::classes_for`](crate::ProductGroup::classes_for) answers it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CredentialRole {
    /// Repairs products.
    AuthorisedRepairer,
    /// Recovers materials from products that are waste.
    Recycler,
    /// Brings used products back to their original performance.
    Remanufacturer,
    /// Prepares used products for a second life: re-use or another purpose.
    PreparerForReuse,
    /// Bought the individual product.
    Purchaser,
    /// Acts on behalf of whoever bought the individual product.
    PurchaserRepresentative,
    /// Makes products available on the market without having made them.
    Distributor,
    /// Market surveillance authority.
    MarketSurveillanceAuthority,
    /// Customs authority.
    CustomsAuthority,
    /// Notified body, which assesses conformity.
    NotifiedBody,
    /// A role this library does not know, by its name.
    Custom(String),
}

impl CredentialRole {
    /// The kind of reader this role attests, which decides who may issue the credential.
    #[must_use]
    pub fn audience(&self) -> Audience {
        match self {
            Self::MarketSurveillanceAuthority | Self::CustomsAuthority | Self::NotifiedBody => {
                Audience::Authority
            }
            Self::AuthorisedRepairer
            | Self::Recycler
            | Self::Remanufacturer
            | Self::PreparerForReuse
            | Self::Purchaser
            | Self::PurchaserRepresentative
            | Self::Distributor
            | Self::Custom(_) => Audience::LegitimateInterest,
        }
    }
}
