//! [`registry_product_group`] — this workspace's product group, by the registry's code.

use dpp_domain::ProductGroup;

/// The registry's code for batteries.
///
/// 📄 **Published**: the one product group the *DPP Registry Service API* 2.0.0
/// defines a submission for.
pub const PRODUCT_GROUP_BATTERIES: &str = "BATTERIES";

/// Whether a submission for the group with this registry code has to name the sub-group.
/// The *DPP Registry Service API* 2.0.0 asks it of batteries.
pub(crate) fn needs_sub_group(code: &str) -> bool {
    code == PRODUCT_GROUP_BATTERIES
}

/// The registry's code for `group`, or `None` where none is known.
///
/// `None` is not a code to fall back from. The published submission request is
/// defined for batteries alone, and no other group's code has been seen; filing
/// a registration under this workspace's own name for the group would name one
/// the registry does not list.
#[must_use]
pub fn registry_product_group(group: &ProductGroup) -> Option<&'static str> {
    match group {
        ProductGroup::Battery => Some(PRODUCT_GROUP_BATTERIES),
        _ => None,
    }
}
