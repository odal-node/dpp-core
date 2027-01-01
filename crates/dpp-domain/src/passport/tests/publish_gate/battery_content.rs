//! The publish gate on mandatory battery content: which fields block a publish,
//! for which battery types, and what the preview promises.

use super::super::super::*;
use crate::product_group::{BatteryData, ProductGroup, ProductGroupData};
use crate::status::PassportStatus;

// Blocking a publish is a serious act, so these cover the boundaries rather
// than the happy path: which category owes what, when the gate does *not* fire,
// and the one hole that is deliberate.

/// Every field the EV category makes mandatory, so a test can remove exactly
/// one and attribute the refusal to it.
pub(super) fn publishable_battery(battery_type: crate::product_group::BatteryType) -> Passport {
    use crate::product_group::{
        BatteryStatus, DynamicPerformance, HazardousSubstance, MaterialComposition, StateOfHealth,
        TemperatureRange,
    };
    let range = TemperatureRange {
        min_c: -20.0,
        max_c: 60.0,
    };
    let mat = || {
        Some(vec![MaterialComposition {
            name: "LiFePO4".into(),
            weight_pct: 100.0,
            cas_number: None,
        }])
    };
    let owes_exhaustion_threshold = matches!(battery_type, crate::product_group::BatteryType::Ev);
    let data = BatteryData {
        battery_type,
        battery_weight_kg: Some(400.0),
        hazardous_substances: Some(vec![HazardousSubstance {
            name: "Nickel sulfate".into(),
            cas_number: None,
            concentration_pct: None,
        }]),
        extinguishing_agent: Some(crate::test_support::sample_text("Class D dry powder")),
        critical_raw_materials: Some(vec![]),
        // Not to be filled as of February 2027, so a publishable passport carries none of the
        // recycled shares and no footprint figure: the gate refuses them.
        co2e_per_unit_kg: None,
        renewable_content_pct: Some(10.0),
        minimal_voltage_v: Some(2.5),
        maximum_voltage_v: Some(4.2),
        original_power_capability_w: Some(150_000.0),
        power_limit_min_w: Some(1_000.0),
        power_limit_max_w: Some(180_000.0),
        expected_lifetime_cycles: Some(3000),
        cycle_life_reference_test: Some(crate::test_support::sample_text("IEC 62660-1:2018")),
        // Point 1(k) is the electric-vehicle row only; the gate refuses it elsewhere.
        capacity_threshold_for_exhaustion_pct: owes_exhaustion_threshold.then_some(80.0),
        not_in_use_temperature_range: Some(range),
        not_in_use_temperature_range_test: Some(crate::test_support::sample_text(
            "IEC 62660-1:2018",
        )),
        initial_round_trip_efficiency_pct: Some(96.0),
        round_trip_efficiency_at_half_cycle_life_pct: Some(92.0),
        internal_cell_resistance_mohm: Some(1.2),
        internal_pack_resistance_mohm: Some(30.0),
        cycle_life_test_c_rate: Some(1.0),
        separate_collection_symbol_applied: Some(true),
        eu_declarations_of_conformity: Some(crate::test_support::sample_documents(
            "declaration-of-conformity",
        )),
        waste_battery_management: Some(crate::test_support::sample_waste_battery_management()),
        // Data points 46 and 47 are one free text and one list of links; the structured
        // composition, the part numbers and the contacts are optional detail beside them.
        detailed_composition: Some(crate::test_support::sample_text(
            "Cathode LiFePO4; anode graphite; electrolyte LiPF6",
        )),
        spare_parts_document: Some(crate::test_support::sample_documents("spare-parts")),
        cathode_material: mat(),
        anode_material: mat(),
        electrolyte_material: mat(),
        component_part_numbers: Some(vec!["PN-1".into()]),
        spare_parts_contacts: Some("spares@example.invalid".into()),
        dismantling_information_document: Some(crate::test_support::sample_documents(
            "dismantling",
        )),
        safety_measures_document: Some(crate::test_support::sample_documents("safety-measures")),
        test_report_document: Some(crate::test_support::sample_documents("test-report")),
        dynamic_performance: Some(Box::new(DynamicPerformance {
            rated_capacity_ah: Some(92.0),
            capacity_fade_pct: Some(0.0),
            power_w: Some(150_000.0),
            power_fade_pct: Some(0.0),
            internal_resistance_mohm: Some(30.0),
            internal_resistance_increase_pct: Some(0.0),
            expected_lifetime_cycles: Some(3000),
            expected_lifetime_years: Some(12.0),
            ..DynamicPerformance::default()
        })),
        state_of_health: Some(Box::new(if owes_exhaustion_threshold {
            StateOfHealth::ElectricVehicle { soce_pct: 99.0 }
        } else {
            health_of_a_stationary_or_lmt_battery()
        })),
        battery_status: Some(BatteryStatus::Original.into()),
        // Guidance data points 7, 8 and 9 — mandatory for every covered category.
        battery_model_id: Some("LFP-64-A".into()),
        manufacturing_place: Some("PL:Wrocław".into()),
        manufacturing_date: Some(
            chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2026, 3, 1, 0, 0, 0).unwrap(),
        ),
        ..crate::test_support::sample_battery_data()
    };
    Passport {
        product_group: ProductGroup::Battery,
        product_group_data: Some(ProductGroupData::Battery(Box::new(data))),
        // Inside Art. 77(1) and before Art. 48(1), so the record owes a passport
        // and no due diligence report: the gate has every fact it needs and
        // nothing the date decides is missing. Tests about the date set their own.
        placed_on_market_date: Some(MARCH_2027),
        // Declared, because first publish holds the data to the version it declares.
        schema_version: crate::test_support::current_schema_version("battery"),
        ..crate::test_support::sample_passport()
    }
}

fn health_of_a_stationary_or_lmt_battery() -> crate::product_group::StateOfHealth {
    crate::product_group::StateOfHealth::StationaryOrLmt {
        remaining_capacity_pct: Some(99.0),
        remaining_capacity_ah: None,
        remaining_power_capability_pct: None,
        remaining_power_capability_w: None,
        remaining_round_trip_efficiency_pct: None,
        self_discharge_rate_pct_per_month: Some(1.5),
        self_discharge_rate_series: None,
        ohmic_resistance_mohm: None,
    }
}

pub(super) const MARCH_2027: chrono::NaiveDate =
    chrono::NaiveDate::from_ymd_opt(2027, 3, 1).unwrap();

/// The JSON pointer of every error a refusal carries, in order.
pub(super) fn refusal_paths(p: &Passport) -> Vec<String> {
    match p.check_mandatory_content() {
        Ok(()) => Vec::new(),
        Err(crate::error::dpp::DppError::Validation(v)) => {
            v.errors.into_iter().map(|e| e.field).collect()
        }
        Err(other) => panic!("the gate refuses with a validation error, not {other}"),
    }
}

pub(super) fn battery_field(p: &mut Passport, mutate: impl FnOnce(&mut BatteryData)) {
    if let Some(ProductGroupData::Battery(b)) = p.product_group_data.as_mut() {
        mutate(b);
    }
}

#[test]
fn a_complete_ev_battery_publishes() {
    let mut p = publishable_battery(crate::product_group::BatteryType::Ev);
    p.transition_to(PassportStatus::Published)
        .expect("a passport carrying every mandatory field must publish");
    assert!(p.retention_locked);
    assert!(p.published_at.is_some());
}

#[test]
fn a_missing_mandatory_field_blocks_names_it_and_leaves_no_lock() {
    let mut p = publishable_battery(crate::product_group::BatteryType::Ev);
    battery_field(&mut p, |b| b.extinguishing_agent = None);

    let err = p
        .transition_to(PassportStatus::Published)
        .expect_err("Annex VI Part A point 9 is mandatory for every covered category");
    let msg = err.to_string();
    assert!(
        msg.contains("extinguishingAgent"),
        "the refusal must name the field: {msg}"
    );
    // A refused publish must leave nothing behind. Retention lock is permanent,
    // so setting it on a failed attempt would make the passport unrepairable.
    assert!(!p.retention_locked, "a refused publish must not lock");
    assert!(p.published_at.is_none());
    assert_eq!(p.status, PassportStatus::Draft);
}

#[test]
fn the_preview_gives_the_same_answer_as_the_attempt_and_changes_nothing() {
    // The gate is reachable without attempting the transition, and asking is
    // not declining: the preview returns the refusal verbatim, and the passport
    // is untouched either way.
    let mut p = publishable_battery(crate::product_group::BatteryType::Ev);
    battery_field(&mut p, |b| b.extinguishing_agent = None);

    let previewed = p
        .check_mandatory_content()
        .expect_err("the preview must refuse what the transition refuses");

    // Asking left no trace.
    assert_eq!(p.status, PassportStatus::Draft);
    assert!(!p.retention_locked);
    assert!(p.published_at.is_none());

    let attempted = p
        .transition_to(PassportStatus::Published)
        .expect_err("the transition must still refuse");
    assert_eq!(
        previewed.to_string(),
        attempted.to_string(),
        "a preview that does not render identically to the refusal is a second \
         opinion, and the two would drift"
    );
}

#[test]
fn the_preview_passes_for_a_passport_that_publishes() {
    let mut p = publishable_battery(crate::product_group::BatteryType::Ev);
    p.check_mandatory_content()
        .expect("a complete passport must preview clean");
    p.transition_to(PassportStatus::Published)
        .expect("and must then actually publish");
}

/// The identity data points the guidance marks mandatory for every covered
/// category, and which live in product group data, each block a publish on
/// their own.
///
/// These were absent from the requirements table *and* from every battery
/// schema property, so a passport could be published carrying none of
/// them: no model identification, and no record of where or when the battery
/// was made. The schema could not even store them — `additionalProperties:
/// false` rejected them — so this test is the guard on both halves of that
/// defect at once. It fails if either the requirements row or the schema
/// property is removed.
///
/// The fourth, the Art. 77(3) unique identifier, is not among them: it is the
/// passport's data carrier identifier, carried on the envelope, and
/// `the_art_77_3_identifier_is_the_carrier_not_a_payload_field` covers it.
#[test]
fn each_identity_data_point_blocks_publish_on_its_own() {
    for (name, clear) in [
        (
            "batteryModelId",
            (|b: &mut BatteryData| b.battery_model_id = None) as fn(&mut BatteryData),
        ),
        ("manufacturingPlace", |b: &mut BatteryData| {
            b.manufacturing_place = None;
        }),
        ("manufacturingDate", |b: &mut BatteryData| {
            b.manufacturing_date = None;
        }),
    ] {
        let mut p = publishable_battery(crate::product_group::BatteryType::Ev);
        battery_field(&mut p, clear);

        let err = match p.transition_to(PassportStatus::Published) {
            Err(e) => e,
            Ok(()) => panic!(
                "{name} is mandatory for every covered category, but the publish was allowed"
            ),
        };
        let msg = format!("{err:?}");
        assert!(msg.contains(name), "the refusal must name {name}: {msg}");
        assert!(!p.retention_locked, "a refused publish must not lock");
        assert_eq!(p.status, PassportStatus::Draft);
    }
}

/// Art. 38(6) and guidance data point 7 make the identification elements alternatives: a
/// model identification with a batch or serial number, *or* a product number, *or* another
/// element. Each alone meets the point, and a draft with none is refused naming all three.
#[test]
fn any_one_identification_field_meets_data_point_7() {
    type Set = fn(&mut BatteryData, Option<String>);
    let fields: [(&str, Set); 3] = [
        ("batteryModelId", |b, v| b.battery_model_id = v),
        ("batteryProductNumber", |b, v| b.battery_product_number = v),
        ("batteryOtherIdentificationElement", |b, v| {
            b.battery_other_identification_element = v;
        }),
    ];
    for category in [
        crate::product_group::BatteryType::Ev,
        crate::product_group::BatteryType::Lmt,
        crate::product_group::BatteryType::Industrial,
    ] {
        for (name, set) in fields {
            let mut p = publishable_battery(category.clone());
            battery_field(&mut p, |b| {
                for (_, clear) in fields {
                    clear(b, None);
                }
                set(b, Some("ID-1".into()));
            });
            p.check_mandatory_content()
                .unwrap_or_else(|e| panic!("{name} alone must meet point 7: {e}"));
        }

        let mut none = publishable_battery(category.clone());
        battery_field(&mut none, |b| {
            for (_, clear) in fields {
                clear(b, None);
            }
        });
        assert_eq!(
            refusal_paths(&none),
            ["/productGroupData/batteryModelId"],
            "{category:?}: one error for the point, not one per alternative"
        );
        let msg = none.check_mandatory_content().unwrap_err().to_string();
        for (name, _) in fields {
            assert!(msg.contains(name), "the refusal names {name}: {msg}");
        }

        // Blank text states nothing, so a blank alternative does not meet the point.
        let mut blank = publishable_battery(category.clone());
        battery_field(&mut blank, |b| {
            b.battery_model_id = Some("   ".into());
            b.battery_product_number = Some(String::new());
        });
        assert_eq!(refusal_paths(&blank).len(), 1, "{category:?}");
    }
}

/// Art. 77(3): the QR code links to the identifier the operator attributes,
/// which is the carrier identifier on the envelope. A superseded
/// `batteryPassportNumber` left empty therefore blocks nothing, because the
/// identifier it used to hold is always present — either attributed, or the
/// default derived from the passport id.
#[test]
fn the_art_77_3_identifier_is_the_carrier_not_a_payload_field() {
    let mut p = publishable_battery(crate::product_group::BatteryType::Ev);
    assert!(!p.effective_carrier_serial().is_empty());
    p.transition_to(PassportStatus::Published)
        .expect("the carrier identifier is the Art. 77(3) identifier");
}

/// Data points 51 to 60 are figures of this battery. A block that holds one of them, or none,
/// published an electric-vehicle passport without the rest.
#[test]
fn a_block_of_measured_figures_does_not_stand_for_the_figures() {
    use crate::product_group::{BatteryType, DynamicPerformance};
    let one = DynamicPerformance {
        rated_capacity_ah: Some(92.0),
        ..DynamicPerformance::default()
    };
    for (stated, missing) in [(DynamicPerformance::default(), 8), (one, 7)] {
        for (battery_type, missing) in [
            (BatteryType::Ev, missing),
            (BatteryType::Lmt, missing),
            (BatteryType::Industrial, 0),
        ] {
            let mut p = publishable_battery(battery_type.clone());
            battery_field(&mut p, |b| {
                b.dynamic_performance = Some(Box::new(stated.clone()));
            });
            let refused = refusal_paths(&p);
            assert_eq!(refused.len(), missing, "{battery_type:?}: {refused:?}");
            assert!(
                refused
                    .iter()
                    .all(|at| at.starts_with("/productGroupData/dynamicPerformance/")),
                "{battery_type:?}: {refused:?}"
            );
        }
    }
}

#[test]
fn every_missing_field_is_reported_at_once() {
    // One-at-a-time reporting turns a single fix into N publish attempts.
    let mut p = publishable_battery(crate::product_group::BatteryType::Ev);
    battery_field(&mut p, |b| {
        b.extinguishing_agent = None;
        b.separate_collection_symbol_applied = None;
    });
    let msg = p
        .transition_to(PassportStatus::Published)
        .unwrap_err()
        .to_string();
    assert!(msg.contains("extinguishingAgent"), "{msg}");
    assert!(msg.contains("separateCollectionSymbolApplied"), "{msg}");
}

#[test]
fn the_ev_only_field_is_demanded_of_ev_and_not_of_lmt() {
    // Annex XIII point 1(k): mandatory for EV, "not to be filled/displayed" for
    // LMT and industrial. The sharpest per-category split in the guidance and
    // the one most easily flattened by a careless edit.
    let mut ev = publishable_battery(crate::product_group::BatteryType::Ev);
    battery_field(&mut ev, |b| b.capacity_threshold_for_exhaustion_pct = None);
    assert!(
        ev.transition_to(PassportStatus::Published).is_err(),
        "1(k) is mandatory for EV"
    );

    let mut lmt = publishable_battery(crate::product_group::BatteryType::Lmt);
    battery_field(&mut lmt, |b| b.capacity_threshold_for_exhaustion_pct = None);
    lmt.transition_to(PassportStatus::Published)
        .expect("1(k) is not applicable to LMT, so its absence cannot block");
}

#[test]
fn industrial_may_publish_without_a_cycle_lifetime() {
    // Point 1(j) reaches industrial batteries only "where lifetime can be
    // expressed in cycles". That carve-out is why the field became optional;
    // the gate must not quietly reintroduce the requirement.
    let mut p = publishable_battery(crate::product_group::BatteryType::Industrial);
    battery_field(&mut p, |b| {
        b.expected_lifetime_cycles = None;
        b.cycle_life_reference_test = None;
        b.cycle_life_test_c_rate = None;
        b.initial_round_trip_efficiency_pct = None;
        b.round_trip_efficiency_at_half_cycle_life_pct = None;
    });
    p.transition_to(PassportStatus::Published)
        .expect("every field removed here is conditional for industrial batteries");
}

#[test]
fn portable_and_sli_are_ungated_and_that_is_deliberate() {
    // The guidance covers EV, LMT and industrial only. Blocking a portable
    // battery would invent a requirement the source declines to state — the
    // defect class this project keeps catching in other people's work. A real
    // hole, held open on purpose until a source covering them exists.
    for t in [
        crate::product_group::BatteryType::Portable,
        crate::product_group::BatteryType::Sli,
    ] {
        let mut p = publishable_battery(t);
        battery_field(&mut p, |b| {
            b.extinguishing_agent = None;
            b.separate_collection_symbol_applied = None;
            b.eu_declaration_of_conformity = None;
        });
        p.transition_to(PassportStatus::Published)
            .expect("no source covers this category, so nothing is gated");
    }
}

#[test]
fn a_republish_is_not_re_gated() {
    // `transition_to` also runs on Suspended → Published. Gating a republish
    // would let a later change to the requirements table strand a passport
    // published lawfully under the earlier one — and retention lock means the
    // operator could not repair it. Content is judged once, at first publish.
    let mut p = publishable_battery(crate::product_group::BatteryType::Ev);
    p.transition_to(PassportStatus::Published).unwrap();
    p.transition_to(PassportStatus::Suspended).unwrap();

    // Stand in for the table tightening under an already-published record.
    battery_field(&mut p, |b| b.extinguishing_agent = None);

    p.transition_to(PassportStatus::Published)
        .expect("a republish must not be blocked by a rule that arrived after issuance");
}

#[test]
fn a_battery_passport_without_product_group_data_cannot_publish() {
    let mut p = Passport {
        product_group: ProductGroup::Battery,
        product_group_data: None,
        ..crate::test_support::sample_passport()
    };
    let err = p.transition_to(PassportStatus::Published).unwrap_err();
    assert!(err.to_string().contains("productGroupData"), "{err}");
}

#[test]
fn a_non_battery_product_group_is_untouched_by_the_gate() {
    let mut p = crate::test_support::sample_passport();
    p.product_group = ProductGroup::Textile;
    p.product_group_data = None;
    p.transition_to(PassportStatus::Published)
        .expect("no requirements table exists for textile, so the gate is inert");
}

#[test]
fn a_non_publish_transition_is_not_gated() {
    // Only publish is judged. An incomplete draft must stay movable, or an
    // operator cannot abandon one they decided not to finish.
    let mut p = publishable_battery(crate::product_group::BatteryType::Ev);
    battery_field(&mut p, |b| b.extinguishing_agent = None);
    p.transition_to(PassportStatus::Retired)
        .expect("retiring an incomplete draft is not a compliance claim");
}
