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
/// identifier names one item. The link is copied as it is recorded.
#[test]
fn a_gtin_is_at_the_level_its_carrier_prints() {
    for (stated, printed, expected) in [
        (Some(Granularity::Model), "", Granularity::Model),
        (Some(Granularity::Batch), "/10/B1", Granularity::Batch),
        (Some(Granularity::Item), "/21/A1", Granularity::Item),
        (None, "/21/A1", Granularity::Item),
    ] {
        let link = format!("https://id.example/01/09506000134352{printed}");
        let mut passport = published();
        passport.granularity = stated;
        passport.batch_id = Some("B1".to_owned());
        passport.qr_code_url = Some(link.clone());

        let header = header(&passport);

        assert_eq!(header.granularity, expected, "{stated:?}");
        assert_eq!(header.unique_product_identifier, link, "{stated:?}");
    }
}

/// What stands before the GTIN, after the path, or as the value of a key does not
/// change what the link names.
#[test]
fn a_link_is_read_by_its_keys() {
    for (level, link) in [
        (
            Granularity::Batch,
            "https://id.example/01/09506000134352/10/21",
        ),
        (
            Granularity::Item,
            "https://id.example/dpp/01/09506000134352/10/B1/21/A1?17=290101#top",
        ),
        (
            Granularity::Model,
            "https://id.example/01/09506000134352?21=A1",
        ),
    ] {
        let mut passport = published();
        passport.granularity = Some(level);
        passport.batch_id = Some("21".to_owned());
        passport.qr_code_url = Some(link.to_owned());

        assert_eq!(header(&passport).unique_product_identifier, link);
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
