//! The words for who may see what: the class of a field, a set of classes, and the role of
//! a reader.
//!
//! A field has one [`Disclosure`] class. A view shows a [`DisclosureSet`]. **The sets are not
//! a ranking**: under Regulation (EU) 2023/1542 Art. 77(2) an authority sees test reports a
//! repairer does not, and the purchaser sees data on the individual battery that neither
//! does, so no number can express who sees more. Which role gets which set is a product
//! group's to say, and is not here.
//!
//! Tier 2, not tier 3, and the tier law is what settles that: the product group catalog
//! names the class of a field. The filter is policy; the vocabulary it filters by is not.

mod audience;
mod class;
mod role;
mod set;
#[cfg(test)]
mod tests;

pub use audience::Audience;
pub use class::{Disclosure, GROUP_OPENABLE_ENVELOPE_FIELDS, PASSPORT_FIELD_DISCLOSURE};
pub use role::CredentialRole;
pub use set::DisclosureSet;
