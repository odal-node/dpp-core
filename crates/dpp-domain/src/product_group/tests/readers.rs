//! Who reads what where the group's act has not said so.

use super::super::ProductGroup;
use crate::catalog::ProductGroupCatalog;
use crate::disclosure::{CredentialRole as Role, DisclosureSet};
use crate::test_support::{POINTS_2_AND_3, POINTS_2_AND_4, every_role};

/// Every group but the one with a table of its own, and one this build does not know.
#[test]
fn a_group_without_a_table_keeps_the_general_one() {
    let catalog = ProductGroupCatalog::new();
    let groups = catalog
        .keys()
        .into_iter()
        .filter(|key| *key != "battery")
        .chain(["packaging"])
        .map(ProductGroup::from_wire_tag);
    let mut asked = 0;
    for group in groups {
        asked += 1;
        for role in every_role() {
            let expected = match role {
                Role::MarketSurveillanceAuthority | Role::CustomsAuthority | Role::NotifiedBody => {
                    POINTS_2_AND_3
                }
                Role::Purchaser | Role::PurchaserRepresentative => DisclosureSet::PUBLIC,
                _ => POINTS_2_AND_4,
            };
            assert_eq!(group.classes_for(&role), expected, "{group:?} {role:?}");
        }
    }
    assert_eq!(asked, 11);
}
