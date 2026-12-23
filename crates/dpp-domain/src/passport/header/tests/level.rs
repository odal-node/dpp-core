//! The level the header states.

use super::super::members::settle;
use super::super::{GranularityConflict, PassportHeader, PassportHeaderError};
use super::common::{SCHEMA, battery, header, published};
use crate::catalog::Granularity;
use crate::identifier::ProductIdentifier;
use crate::passport::Passport;
use crate::product_group::ProductGroupData;
use crate::test_support::{sample_battery_data, sample_textile_data};

/// [`published`], identified by a DID instead of a GTIN.
fn textile_named_by_did() -> Passport {
    let mut passport = published();
    let mut data = sample_textile_data();
    data.product_identifier =
        ProductIdentifier::did("did:web:example.com:product:1").expect("a DID");
    passport.product_group_data = Some(ProductGroupData::Textile(Box::new(data)));
    passport
}

/// [`battery`], identified by a DID instead of a GTIN.
fn battery_named_by_did() -> Passport {
    let mut passport = battery();
    let mut data = sample_battery_data();
    data.product_identifier =
        ProductIdentifier::did("did:web:example.com:product:1").expect("a DID");
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(data)));
    passport
}

/// A GTIN passport that states no level prints a serial after it, so its
/// identifier names one item.
#[test]
fn a_gtin_is_at_the_level_its_carrier_prints() {
    for (stated, expected) in [
        (Some(Granularity::Model), Granularity::Model),
        (Some(Granularity::Batch), Granularity::Batch),
        (Some(Granularity::Item), Granularity::Item),
        (None, Granularity::Item),
    ] {
        let mut passport = published();
        passport.granularity = stated;
        passport.batch_id = Some("B1".to_owned());

        assert_eq!(header(&passport).granularity, expected, "{stated:?}");
    }
}

#[test]
fn another_identifier_is_at_the_level_the_passport_states() {
    let mut passport = textile_named_by_did();
    passport.granularity = Some(Granularity::Model);

    assert_eq!(header(&passport).granularity, Granularity::Model);
}

#[test]
fn the_act_supplies_the_level_a_passport_leaves_unstated() {
    let mut passport = battery_named_by_did();
    passport.granularity = None;

    assert_eq!(header(&passport).granularity, Granularity::Item);
}

/// A batch-level passport with no batch id has no carrier to print, and it is
/// still held to the act.
#[test]
fn a_level_the_act_contradicts_is_refused() {
    for level in [Granularity::Model, Granularity::Batch] {
        let mut passport = battery();
        passport.granularity = Some(level);
        passport.batch_id = None;
        let conflict = GranularityConflict {
            stated: level,
            fixed: Granularity::Item,
        };

        assert_eq!(PassportHeader::level(&passport), Err(conflict));
        assert_eq!(
            PassportHeader::from_passport(&passport, SCHEMA),
            Err(PassportHeaderError::Granularity(conflict))
        );
    }
}

/// The act's level and the passport's, side by side. A level is never defaulted.
#[test]
fn the_act_wins_and_no_level_is_invented() {
    use Granularity::{Batch, Item};

    assert_eq!(
        settle(Some(Batch), Some(Item)),
        Err(GranularityConflict {
            stated: Batch,
            fixed: Item
        })
    );
    assert_eq!(settle(Some(Item), Some(Item)), Ok(Some(Item)));
    assert_eq!(settle(None, Some(Item)), Ok(Some(Item)));
    assert_eq!(settle(Some(Batch), None), Ok(Some(Batch)));
    assert_eq!(settle(None, None), Ok(None));
}
