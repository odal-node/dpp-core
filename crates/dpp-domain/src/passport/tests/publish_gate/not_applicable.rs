//! The publish gate refuses a field the guidance marks not to be filled, for this battery's
//! category and facts, when it is stated with a value that is not blank.
//!
//! Three kinds of row are barred, and each is covered: a data point whose format is not
//! set yet, one that repeats another, and one a category does not owe.

use super::super::publish_gate::battery_content::{
    MARCH_2027, battery_field, publishable_battery, refusal_paths,
};
use crate::product_group::{BatteryData, BatteryType, DueDiligenceOperatorScope as Scope};
use crate::status::PassportStatus;

const CATEGORIES: [fn() -> BatteryType; 3] = [
    || BatteryType::Ev,
    || BatteryType::Lmt,
    || BatteryType::Industrial,
];

type Setter = fn(&mut BatteryData);

/// A battery that states `set`, refused at `path` and for nothing else, in each category.
fn assert_refused_alone(path: &str, set: fn(&mut BatteryData), categories: &[fn() -> BatteryType]) {
    for category in categories {
        let mut p = publishable_battery(category());
        battery_field(&mut p, set);
        assert_eq!(
            refusal_paths(&p),
            [format!("/productGroupData/{path}")],
            "{path} for {:?}",
            category()
        );
        let err = p.transition_to(PassportStatus::Published).unwrap_err();
        assert!(
            err.to_string().contains(path),
            "the refusal names {path}: {err}"
        );
        assert!(!p.retention_locked, "a refused publish must not lock");
        assert_eq!(p.status, PassportStatus::Draft);
    }
}

/// Deferred: the footprint declaration, the legacy class and the per-unit figure wait for the
/// implementing act, and the recycled shares for the delegated one.
#[test]
fn a_deferred_data_point_is_refused_in_every_category() {
    let fields: [(&str, Setter); 8] = [
        ("carbonFootprintDeclaration", |b| {
            b.carbon_footprint_declaration =
                Some(crate::test_support::sample_carbon_footprint_declaration());
        }),
        ("carbonFootprintClass", |b| {
            b.carbon_footprint_class =
                Some(crate::product_group::CarbonFootprintClass::new("B").expect("valid label"));
        }),
        ("co2ePerUnitKg", |b| b.co2e_per_unit_kg = Some(85.4)),
        ("recycledContentCobaltPct", |b| {
            b.recycled_content_cobalt_pct = Some(4.0);
        }),
        ("recycledContentLithiumPct", |b| {
            b.recycled_content_lithium_pct = Some(4.0);
        }),
        ("recycledContentNickelPct", |b| {
            b.recycled_content_nickel_pct = Some(4.0);
        }),
        ("recycledContentLeadPct", |b| {
            b.recycled_content_lead_pct = Some(0.0);
        }),
        // A value of zero is a value: only absence and blank text state nothing.
        ("recycledContentCobaltPct", |b| {
            b.recycled_content_cobalt_pct = Some(0.0);
        }),
    ];
    for (path, set) in fields {
        assert_refused_alone(path, set, &CATEGORIES);
    }
}

/// Not for this category: point 1(k) is the electric-vehicle row, barred for LMT and
/// industrial, which the passport's own fixture therefore leaves out.
#[test]
fn the_exhaustion_threshold_is_refused_for_lmt_and_industrial_and_owed_by_ev() {
    assert_refused_alone(
        "capacityThresholdForExhaustionPct",
        |b| b.capacity_threshold_for_exhaustion_pct = Some(80.0),
        &[|| BatteryType::Lmt, || BatteryType::Industrial],
    );

    let mut ev = publishable_battery(BatteryType::Ev);
    ev.check_mandatory_content()
        .expect("an EV battery states it, and publishes");
    battery_field(&mut ev, |b| b.capacity_threshold_for_exhaustion_pct = None);
    assert_eq!(
        refusal_paths(&ev),
        ["/productGroupData/capacityThresholdForExhaustionPct"],
        "and is refused for want of it"
    );
}

/// Repetition: data point 25, the rated capacity of point 1(g), repeats the nominal capacity
/// (data point 11) and is not to be filled. It has no row, as data point 16 has none: a row
/// named a top-level key that a passport's data cannot carry, since the measured figure is
/// `dynamicPerformance.ratedCapacityAh`, a different data point. The Ah figure is owed through
/// `nominalCapacityAh` alone, and nothing is barred for the repetition.
#[test]
fn a_repeating_data_point_has_no_row_and_bars_nothing() {
    use dpp_rules::batteries::battery_facts::BatteryFacts;
    use dpp_rules::batteries::passport_content::{fields_not_applicable, mandatory_fields};

    for category in ["ev", "lmt", "industrial"] {
        let barred: Vec<&str> = fields_not_applicable(
            &["ratedCapacityAh", "nominalCapacityAh"],
            category,
            BatteryFacts::default(),
        )
        .collect();
        assert!(barred.is_empty(), "{category}: {barred:?}");
        let owed: Vec<&str> = mandatory_fields(category, BatteryFacts::default()).collect();
        assert!(owed.contains(&"nominalCapacityAh"), "{category}");
        assert!(!owed.contains(&"ratedCapacityAh"), "{category}");
    }
}

// ── dueDiligenceUrl: refused while the table says so, on the date of the check ──
//
// The passport carries the address of the report of Art. 52(3) from 18 August 2028
// (data point 19 of version 4 of the Commission's guidance), and the due diligence
// obligations of Art. 48(1) apply from 18 August 2027. A battery placed in between is
// under the chapter and states no address yet.

const DUE_DILIGENCE_DUTY_FROM: chrono::NaiveDate =
    chrono::NaiveDate::from_ymd_opt(2027, 8, 18).unwrap();
const DUE_DILIGENCE_FROM: chrono::NaiveDate = chrono::NaiveDate::from_ymd_opt(2028, 8, 18).unwrap();

#[test]
fn the_due_diligence_address_is_refused_before_its_date_and_accepted_after() {
    let url = || Some("https://example.invalid/due-diligence".to_owned());

    // Before the passport's date it is not to be filled: in February and March 2027, on the
    // day Art. 48(1) applies, in the year after it, and on the day before 18 August 2028.
    for before in [
        MARCH_2027,
        DUE_DILIGENCE_DUTY_FROM.pred_opt().unwrap(),
        DUE_DILIGENCE_DUTY_FROM,
        chrono::NaiveDate::from_ymd_opt(2028, 1, 1).unwrap(),
        DUE_DILIGENCE_FROM.pred_opt().unwrap(),
    ] {
        let mut p = publishable_battery(BatteryType::Ev);
        p.placed_on_market_date = Some(before);
        battery_field(&mut p, |b| b.due_diligence_url = url());
        assert_eq!(
            refusal_paths(&p),
            ["/productGroupData/dueDiligenceUrl"],
            "placed {before}"
        );
        // Without the address the same battery publishes, and is asked for no declaration.
        let mut p = publishable_battery(BatteryType::Ev);
        p.placed_on_market_date = Some(before);
        p.transition_to(PassportStatus::Published)
            .expect("no address is owed yet, and no declaration is asked for");
    }

    // From 18 August 2028 it is owed by a declared subject, and so it is accepted.
    let mut p = publishable_battery(BatteryType::Ev);
    p.placed_on_market_date = Some(DUE_DILIGENCE_FROM);
    battery_field(&mut p, |b| {
        b.due_diligence_operator_scope = Some(Scope::Subject);
        b.due_diligence_url = url();
    });
    p.transition_to(PassportStatus::Published)
        .expect("a declared subject states the address it owes");

    // An operator Art. 47 exempts owes none, and the table does not bar it: Exempt is not
    // NotApplicable. That holds from the first day.
    let mut p = publishable_battery(BatteryType::Ev);
    p.placed_on_market_date = Some(DUE_DILIGENCE_FROM);
    battery_field(&mut p, |b| {
        b.due_diligence_operator_scope = Some(Scope::BelowTurnoverThreshold);
        b.due_diligence_url = url();
    });
    p.check_mandatory_content()
        .expect("only a row the table bars is refused");

    // Inside the window the same exempt operator, which states the address, is refused as any
    // operator is: the field is not to be filled yet, whoever the operator is.
    let mut p = publishable_battery(BatteryType::Ev);
    p.placed_on_market_date = Some(DUE_DILIGENCE_DUTY_FROM);
    battery_field(&mut p, |b| {
        b.due_diligence_operator_scope = Some(Scope::BelowTurnoverThreshold);
        b.due_diligence_url = url();
    });
    assert_eq!(
        refusal_paths(&p),
        ["/productGroupData/dueDiligenceUrl"],
        "an exempt operator is refused for stating it before the date, as any operator is"
    );
}

/// A first publish judges the content once. A republish is not judged again, so a passport
/// published before a row barred a field it carries can still be republished.
#[test]
fn a_republish_is_not_held_to_the_barred_fields() {
    let mut p = publishable_battery(BatteryType::Ev);
    p.transition_to(PassportStatus::Published).unwrap();
    p.transition_to(PassportStatus::Suspended).unwrap();
    battery_field(&mut p, |b| b.co2e_per_unit_kg = Some(85.4));
    p.transition_to(PassportStatus::Published)
        .expect("content is judged at first publish only");
}

/// The refusal reads the data by category, so a category the guidance does not cover is
/// still ungated: nothing is barred for it, as nothing is owed.
#[test]
fn portable_and_sli_batteries_are_not_refused_for_a_barred_field() {
    for t in [BatteryType::Portable, BatteryType::Sli] {
        let mut p = publishable_battery(t);
        battery_field(&mut p, |b| b.co2e_per_unit_kg = Some(85.4));
        p.transition_to(PassportStatus::Published)
            .expect("no source covers this category");
    }
}

/// The bar is part of what an owed passport looks like. A voluntary one may state such a
/// field, whether the battery is outside the obligation by its day or by its capacity, and
/// whether or not it states a capacity its day makes irrelevant.
#[test]
fn a_voluntary_passport_is_not_refused_for_a_barred_field() {
    let before = chrono::NaiveDate::from_ymd_opt(2027, 2, 17);
    for (category, capacity_kwh, placed) in [
        (BatteryType::Ev, None, before),
        (BatteryType::Lmt, None, before),
        (BatteryType::Industrial, Some(48.0), before),
        (BatteryType::Industrial, None, before),
        (BatteryType::Industrial, Some(2.0), Some(MARCH_2027)),
    ] {
        let case = format!("{category:?} {capacity_kwh:?} {placed:?}");
        let mut p = publishable_battery(category);
        p.placed_on_market_date = placed;
        battery_field(&mut p, |b| {
            b.rated_capacity_kwh = capacity_kwh;
            b.co2e_per_unit_kg = Some(85.4);
            b.due_diligence_url = Some("https://example.com/report".to_owned());
        });
        p.transition_to(PassportStatus::Published)
            .unwrap_or_else(|e| panic!("{case}: {e}"));
    }
}
