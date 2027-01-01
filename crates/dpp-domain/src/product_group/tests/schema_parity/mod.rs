//! Parity between each typed product group's Rust type and its current embedded
//! JSON schema, in both directions and at every depth.
//!
//! Each group has one sample with every `Option` set, every nested object filled and
//! every array holding a filled element. The sample is serialised and its keys are
//! compared with the schema's properties, recursively:
//!
//! - a key the type emits that the schema does not declare fails validation, since
//!   every product group schema is `additionalProperties: false`;
//! - a property the schema declares that the type does not emit is dropped when a
//!   passport is read through the type, and lost on the next write.
//!
//! `$ref` is followed, and an array is compared item by item. A `oneOf` or `anyOf` is
//! compared through the alternatives whose `const` keys the value agrees with. A sample
//! serialises one alternative, so the others are compared through the values that
//! `comparison::alternative_values` lists, and the test fails if one has none. A keyword
//! that can declare properties and is not modelled is reported, never skipped.
//!
//! The real disagreements the comparison finds are listed in `KNOWN_MISMATCHES`. The
//! test fails on an entry that no longer disagrees, as well as on one that is not listed.

pub(super) mod comparison;
mod full_documents;
mod identifier_check_digits;
mod identifier_every_version;
mod identifier_paths;
mod integer_reads;
mod parity;
mod planted;
pub(super) mod samples;
mod shipped;
