//! [`registry_product_group`] — this workspace's product group, by the registry's code.

use dpp_domain::ProductGroup;

use super::ProductSubGroup;
use crate::semantic::Subgroup;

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

/// The registry's code for the sub-group a product is in, or `None` where none is known.
///
/// `category` is what the passport states within its group, as
/// [`RegistrationRequest::category_in_group`] carries it: a battery's `ev`, `lmt` or
/// `industrial`. A portable or a starting, lighting and ignition battery is in no
/// sub-group of the Commission's battery model, so it has no code here.
///
/// 📄 `EVB` and `LMT` are **published**, as the examples of the *DPP Registry Service API*
/// 2.0.0.
///
/// ⚠️ `IND` is **assumed**: the sub-group is `ind` in the Commission's battery model, which
/// writes the other two `evb` and `lmt`. The registry lists its codes at
/// [`PRODUCT_GROUPS_PATH`](crate::PRODUCT_GROUPS_PATH), and a caller that has read them
/// follows that list.
///
/// [`RegistrationRequest::category_in_group`]:
///     dpp_domain::ports::registry_sync::RegistrationRequest::category_in_group
#[must_use]
pub fn registry_product_sub_group(group: &ProductGroup, category: &str) -> Option<ProductSubGroup> {
    if *group != ProductGroup::Battery {
        return None;
    }
    let category = serde_json::from_value(category.into()).ok()?;
    let sub_group = Subgroup::of(&category).ok()?;
    ProductSubGroup::new(sub_group.key().to_ascii_uppercase()).ok()
}
