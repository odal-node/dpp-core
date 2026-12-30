//! ProductGroup access policy — the per-field disclosure contract and the filter that
//! applies it.
//!
//! Which fields a role may see describes what a passport *is*: the classes are
//! declared as data in the product group manifests, and the contract is part of what
//! the standard promises third parties.
//!
//! Three questions, three places. A credential proves the role of a reader (`dpp-vc`). The
//! product group says which classes that role reads
//! ([`ProductGroup::classes_for`](crate::ProductGroup::classes_for)). This maps the classes to
//! fields.

mod assessments;
pub mod filter;
pub mod passport_view;
pub mod policy;
#[cfg(test)]
mod tests;

pub use assessments::without_revealing_details;
pub use filter::{PolicyDecision, filter_by_classes, filter_by_classes_in_scope};
pub use passport_view::redact_passport;
pub use policy::{DocumentScope, ProductGroupAccessPolicy};
