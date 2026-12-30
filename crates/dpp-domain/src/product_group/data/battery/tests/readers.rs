//! Every row of the battery's table of readers, against Art. 77(2) of Regulation (EU) 2023/1542.

use crate::disclosure::{CredentialRole as Role, Disclosure};
use crate::product_group::ProductGroup;
use crate::test_support::{every_role, reader_sets};

/// The points of Annex XIII beside point 1 that `role` reads.
fn points(role: &Role) -> Vec<u8> {
    let classes = ProductGroup::Battery.classes_for(role);
    assert!(classes.contains(Disclosure::Public), "{role:?}");
    [
        (2, Disclosure::Restricted),
        (3, Disclosure::Conformity),
        (4, Disclosure::Individual),
    ]
    .into_iter()
    .filter(|(_, class)| classes.contains(*class))
    .map(|(point, _)| point)
    .collect()
}

#[test]
fn each_reader_of_a_battery_passport_reads_their_points() {
    for role in every_role() {
        let expected: &[u8] = match &role {
            // Third subparagraph, point (a).
            Role::AuthorisedRepairer
            | Role::Remanufacturer
            | Role::PreparerForReuse
            | Role::Recycler => &[2],
            // Third subparagraph, point (b).
            Role::Purchaser | Role::PurchaserRepresentative => &[4],
            // Second subparagraph, point (b).
            Role::MarketSurveillanceAuthority | Role::NotifiedBody => &[2, 3],
            // Not named.
            Role::Distributor | Role::CustomsAuthority | Role::Custom(_) => &[],
        };
        assert_eq!(points(&role), expected, "{role:?}");
    }
}

#[test]
fn nobody_reads_the_model_and_the_single_battery_together() {
    for classes in reader_sets(&ProductGroup::Battery) {
        assert!(
            !(classes.contains(Disclosure::Restricted) && classes.contains(Disclosure::Individual)),
            "{classes:?}"
        );
    }
}

/// A group that was built by hand under the battery's key is a battery.
#[test]
fn the_key_decides_and_not_how_the_group_was_built() {
    for role in every_role() {
        assert_eq!(
            ProductGroup::Other("battery".into()).classes_for(&role),
            ProductGroup::Battery.classes_for(&role),
            "{role:?}"
        );
    }
}
