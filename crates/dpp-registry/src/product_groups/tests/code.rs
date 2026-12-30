//! The registry's product-group codes.

use dpp_domain::ProductGroup;

use super::super::{PRODUCT_GROUP_BATTERIES, registry_product_group, registry_product_sub_group};

#[test]
fn batteries_are_named_by_the_registry_s_code_not_ours() {
    assert_eq!(
        registry_product_group(&ProductGroup::Battery),
        Some(PRODUCT_GROUP_BATTERIES)
    );
    assert_ne!(
        PRODUCT_GROUP_BATTERIES,
        ProductGroup::Battery.wire_str(),
        "the registry's code and this workspace's name differ, which is why the mapping exists"
    );
}

/// No other group's code has been seen, and none is invented.
#[test]
fn a_group_the_registry_does_not_list_has_no_code() {
    for group in [
        ProductGroup::Textile,
        ProductGroup::Steel,
        ProductGroup::Other("detergents-2031".into()),
    ] {
        assert_eq!(registry_product_group(&group), None, "{group:?}");
    }
}

/// The three battery sub-groups of the Commission's model, from the category a passport
/// states. The published submission request is refused without one.
#[test]
fn a_battery_s_category_names_its_sub_group() {
    for (category, code) in [("ev", "EVB"), ("lmt", "LMT"), ("industrial", "IND")] {
        let sub_group = registry_product_sub_group(&ProductGroup::Battery, category);
        assert_eq!(sub_group.unwrap().as_str(), code, "{category}");
    }
}

#[test]
fn no_sub_group_is_invented() {
    for category in ["portable", "starting-lighting-ignition", "EVB", "", "van"] {
        let sub_group = registry_product_sub_group(&ProductGroup::Battery, category);
        assert_eq!(sub_group, None, "{category}");
    }
    assert_eq!(
        registry_product_sub_group(&ProductGroup::Textile, "ev"),
        None
    );
}
