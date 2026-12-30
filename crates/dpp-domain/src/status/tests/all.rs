//! Every `PassportStatus` variant is reachable and enumerated.

use std::iter::successors;

use super::super::lifecycle::PassportStatus;

/// The variant after `status`, in the order [`PassportStatus::ALL`] lists them.
///
/// Exhaustive with no catch-all, so a new variant stops this compiling until it
/// is given a place in the chain.
fn after(status: &PassportStatus) -> Option<PassportStatus> {
    match status {
        PassportStatus::Draft => Some(PassportStatus::Published),
        PassportStatus::Published => Some(PassportStatus::Suspended),
        PassportStatus::Suspended => Some(PassportStatus::Retired),
        PassportStatus::Retired => Some(PassportStatus::Superseded),
        PassportStatus::Superseded => Some(PassportStatus::Deactivated),
        PassportStatus::Deactivated => None,
    }
}

/// `ALL` must list every variant.
///
/// A new variant goes into [`after`]'s chain to compile, and the chain then
/// differs from `ALL` until `ALL` lists it too. That matters because downstream
/// consumers cannot enumerate this enum at all (it is `#[non_exhaustive]`) and
/// inherit any gap in `ALL` silently. The API description of a consumer omitted
/// `superseded` and `deactivated` for exactly that reason.
#[test]
fn all_lists_every_variant() {
    let chain: Vec<_> = successors(Some(PassportStatus::Draft), after).collect();
    assert_eq!(chain, PassportStatus::ALL);
}

/// Every listed status must have a distinct wire string, since `ALL` is what
/// a consumer builds its documented value set from.
#[test]
fn all_wire_strings_are_distinct() {
    let mut seen = std::collections::BTreeSet::new();
    for status in PassportStatus::ALL {
        assert!(
            seen.insert(status.to_string()),
            "two statuses serialise to the same wire string: {status}"
        );
    }
}
