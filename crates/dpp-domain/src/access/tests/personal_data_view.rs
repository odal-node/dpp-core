//! Who sees a statement about personal data: exactly the audiences that see the
//! field it is about, and never the public.

use crate::access::{ProductGroupAccessPolicy, filter_by_classes, redact_passport};
use crate::disclosure::DisclosureSet;
use crate::passport::Passport;
use crate::personal_data::{HeldOutside, LawfulBasis, PersonalDataRecordId, PersonalDataStatement};
use crate::product_group::{ProductGroup, ProductGroupData};
use crate::test_support::{POINTS_2_AND_3, POINTS_2_AND_4};

fn with_statement(product_group: ProductGroup, version: &str, field: &str) -> Passport {
    let data = match product_group {
        ProductGroup::Battery => {
            ProductGroupData::Battery(Box::new(crate::test_support::sample_battery_data()))
        }
        _ => ProductGroupData::Textile(Box::new(crate::test_support::sample_textile_data())),
    };
    let mut passport = Passport {
        product_group,
        product_group_data: Some(data),
        schema_version: version.into(),
        ..crate::test_support::sample_passport()
    };
    passport.personal_data.insert(
        field.into(),
        PersonalDataStatement::HeldOutside(HeldOutside::new(
            LawfulBasis::Consent,
            PersonalDataRecordId::new("rec-1"),
        )),
    );
    passport
}

fn sees_statement(passport: &Passport, classes: DisclosureSet) -> bool {
    redact_passport(passport, classes)
        .0
        .get("personalData")
        .is_some()
}

/// Battery accidents are Annex XIII point 4 data: a legitimate interest sees
/// the statement about them, and an authority does not, as it does not see the
/// field.
#[test]
fn a_statement_about_individual_data_goes_only_to_a_legitimate_interest() {
    let passport = with_statement(
        ProductGroup::Battery,
        "2.8.0",
        "usageHistory.negativeEvents",
    );
    assert!(!sees_statement(&passport, DisclosureSet::PUBLIC));
    assert!(sees_statement(&passport, POINTS_2_AND_4));
    assert!(!sees_statement(&passport, POINTS_2_AND_3));
}

/// The successor of the negative events, one text keyed by language, is individual data as the
/// key it supersedes is: its statement goes to a legitimate interest alone, and the text is
/// served whole to that audience and to no other.
#[test]
fn the_successor_of_the_negative_events_is_individual_data_too() {
    let mut passport = with_statement(
        ProductGroup::Battery,
        "2.12.0",
        "usageHistory.negativeEventsDescription",
    );
    if let Some(ProductGroupData::Battery(battery)) = passport.product_group_data.as_mut() {
        battery.usage_history = Some(Box::new(crate::product_group::UsageHistory {
            negative_events_description: Some(crate::test_support::sample_text(
                "Collision; pack housing deformed",
            )),
            ..crate::product_group::UsageHistory::default()
        }));
    }
    assert!(!sees_statement(&passport, DisclosureSet::PUBLIC));
    assert!(sees_statement(&passport, POINTS_2_AND_4));
    assert!(!sees_statement(&passport, POINTS_2_AND_3));

    for (classes, sees) in [
        (DisclosureSet::PUBLIC, false),
        (POINTS_2_AND_3, false),
        (POINTS_2_AND_4, true),
    ] {
        let view = redact_passport(&passport, classes).0;
        let events = view["productGroupData"]
            .get("usageHistory")
            .and_then(|usage| usage.get("negativeEventsDescription"));
        assert_eq!(
            events.cloned(),
            sees.then(|| serde_json::json!({ "en-IE": "Collision; pack housing deformed" })),
            "{classes:?}"
        );
    }
}

/// The textile repair log is public, and its statement still is not: whether
/// personal data about one item exists is not the public's to learn.
#[test]
fn a_statement_about_a_public_field_is_still_withheld_from_the_public() {
    let passport = with_statement(ProductGroup::Textile, "1.4.0", "repairHistoryUrl");
    assert!(!sees_statement(&passport, DisclosureSet::PUBLIC));
    assert!(sees_statement(&passport, POINTS_2_AND_4));
    assert!(sees_statement(&passport, POINTS_2_AND_3));
}

/// The statement served is the one stored, under its field's path.
#[test]
fn a_visible_statement_is_served_whole() {
    let passport = with_statement(
        ProductGroup::Battery,
        "2.8.0",
        "usageHistory.negativeEvents",
    );
    let view = redact_passport(&passport, POINTS_2_AND_4).0;
    assert_eq!(
        view["personalData"],
        serde_json::json!({
            "usageHistory.negativeEvents": {
                "held": "outside", "lawfulBasis": "consent", "record": "rec-1"
            }
        })
    );
}

/// With no policy for the passport's version nothing can say which statements
/// a field's audience covers, so none is served — the same fail-closed answer
/// the product-group data gets.
#[test]
fn an_unknown_schema_version_serves_no_statement() {
    let passport = with_statement(
        ProductGroup::Battery,
        "9.9.9",
        "usageHistory.negativeEvents",
    );
    for classes in [DisclosureSet::PUBLIC, POINTS_2_AND_4, POINTS_2_AND_3] {
        assert!(!sees_statement(&passport, classes), "{classes:?}");
    }
}

/// A consumer driving the raw filter instead of `redact_passport` gets the
/// envelope class, which has to fail safe on its own.
#[test]
fn the_raw_filter_keeps_statements_off_the_public_and_authority_views() {
    let passport = with_statement(
        ProductGroup::Battery,
        "2.8.0",
        "usageHistory.negativeEvents",
    );
    let doc = serde_json::to_value(&passport).unwrap();
    let policy = ProductGroupAccessPolicy::passport_default();
    for classes in [DisclosureSet::PUBLIC, POINTS_2_AND_3] {
        let view = filter_by_classes(&doc, &policy, classes).filtered_data;
        assert!(view.get("personalData").is_none(), "{classes:?}");
    }
}
