//! The facts the publish gate reads about a battery, read by a caller that holds
//! no `Passport`.

use super::super::*;
use chrono::NaiveDate;
use dpp_rules::batteries::due_diligence::DueDiligenceSecondLife;
use dpp_rules::common::date::CalendarDate;

const MARCH_2027: NaiveDate = NaiveDate::from_ymd_opt(2027, 3, 1).unwrap();

fn battery(status: Option<BatteryStatus>, placed: Option<NaiveDate>) -> BatteryData {
    BatteryData {
        battery_status: status.map(AsWritten::from),
        placed_on_market_date: placed,
        ..crate::test_support::sample_battery_data()
    }
}

#[test]
fn a_repurposed_re_used_or_remanufactured_battery_takes_the_second_life_limb() {
    for status in [
        BatteryStatus::Repurposed,
        BatteryStatus::ReUsed,
        BatteryStatus::Remanufactured,
    ] {
        let facts = battery(Some(status), None)
            .content_facts(None)
            .expect("one date at most, so nothing disagrees");
        assert_eq!(
            facts.second_life,
            DueDiligenceSecondLife::PlacedBeforeOperations,
            "{status:?} was on the market before the operation"
        );
    }
}

#[test]
fn an_original_or_waste_battery_or_one_with_no_stated_status_takes_no_second_life_limb() {
    for status in [
        Some(BatteryStatus::Original),
        Some(BatteryStatus::Waste),
        None,
    ] {
        let facts = battery(status, None)
            .content_facts(None)
            .expect("one date at most, so nothing disagrees");
        assert_eq!(
            facts.second_life,
            DueDiligenceSecondLife::None,
            "{status:?}"
        );
    }
}

#[test]
fn a_caller_holding_no_date_gets_the_batterys_own_placing_date() {
    let facts = battery(None, Some(MARCH_2027))
        .content_facts(None)
        .expect("only the battery states a date");
    assert_eq!(facts.placed_on_market, Some(CalendarDate::new(2027, 3, 1)));
}

#[test]
fn placing_dates_that_disagree_are_refused_and_agreeing_ones_are_not() {
    let other = NaiveDate::from_ymd_opt(2030, 1, 1).unwrap();

    let err = battery(None, Some(MARCH_2027))
        .content_facts(Some(other))
        .expect_err("two dates that differ cannot both be the one meant");
    assert_eq!(err.field, "/productGroupData/placedOnMarketDate");

    battery(None, Some(MARCH_2027))
        .content_facts(Some(MARCH_2027))
        .expect("the same date twice is one date");
}
