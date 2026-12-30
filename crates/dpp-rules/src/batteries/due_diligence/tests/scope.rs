//! Art. 47 and Art. 48(1): the date, the two exemptions, and the missing facts.

use super::super::*;
use crate::common::date::CalendarDate;

const DAY_BEFORE: CalendarDate = CalendarDate::new(2028, 8, 17);

/// The law's date and the passport's differ: the obligations apply from 18 August 2027 and
/// the passport carries the address of the report from 18 August 2028, which is version 4 of
/// the Commission's guidance, data point 19. The law's date has not moved.
#[test]
fn the_passport_date_is_a_year_after_the_date_of_the_duty() {
    assert_eq!(DUE_DILIGENCE_REQUIRED_FROM, CalendarDate::new(2027, 8, 18));
    assert_eq!(DUE_DILIGENCE_PASSPORT_FROM, CalendarDate::new(2028, 8, 18));
    assert!(DUE_DILIGENCE_REQUIRED_FROM < DUE_DILIGENCE_PASSPORT_FROM);
}

/// A battery placed between the two dates is under the chapter and carries no address yet,
/// whatever its operator declares. On either edge of the window the answer is the same, and
/// a declaration is not asked for.
#[test]
fn a_battery_placed_while_the_duty_applies_and_the_passport_does_not_yet_carry_it() {
    let original = DueDiligenceSecondLife::None;
    for placed in [
        DUE_DILIGENCE_REQUIRED_FROM,
        CalendarDate::new(2028, 1, 1),
        DAY_BEFORE,
    ] {
        for operator in [
            None,
            Some(OperatorScope::Subject),
            Some(OperatorScope::BelowTurnoverThreshold),
        ] {
            assert_eq!(
                due_diligence_scope(Some(placed), original, operator),
                DueDiligenceScope::NotYetBinding,
                "{placed:?} {operator:?}"
            );
        }
    }
}

#[test]
fn the_date_is_inclusive() {
    let original = DueDiligenceSecondLife::None;
    let subject = Some(OperatorScope::Subject);
    assert_eq!(
        due_diligence_scope(Some(DAY_BEFORE), original, subject),
        DueDiligenceScope::NotYetBinding
    );
    assert_eq!(
        due_diligence_scope(Some(DUE_DILIGENCE_PASSPORT_FROM), original, subject),
        DueDiligenceScope::Required
    );
}

#[test]
fn a_missing_date_is_not_an_exemption() {
    let scope = due_diligence_scope(
        None,
        DueDiligenceSecondLife::None,
        Some(OperatorScope::BelowTurnoverThreshold),
    );
    assert_eq!(scope, DueDiligenceScope::PlacingDateUnknown);
    assert!(scope.is_undetermined());
}

#[test]
fn a_missing_declaration_is_not_an_exemption() {
    let scope = due_diligence_scope(
        Some(DUE_DILIGENCE_PASSPORT_FROM),
        DueDiligenceSecondLife::None,
        None,
    );
    assert_eq!(scope, DueDiligenceScope::OperatorScopeUndeclared);
    assert!(scope.is_undetermined());
}

#[test]
fn the_declaration_is_not_asked_for_before_the_date() {
    // A battery placed before the passport carries the address owes none there, so whether
    // its operator would have been subject is not a question with any consequence.
    assert_eq!(
        due_diligence_scope(Some(DAY_BEFORE), DueDiligenceSecondLife::None, None),
        DueDiligenceScope::NotYetBinding
    );
}

#[test]
fn the_turnover_limb_exempts_on_the_declaration() {
    assert_eq!(
        due_diligence_scope(
            Some(DUE_DILIGENCE_PASSPORT_FROM),
            DueDiligenceSecondLife::None,
            Some(OperatorScope::BelowTurnoverThreshold),
        ),
        DueDiligenceScope::ExemptBelowTurnoverThreshold
    );
}

#[test]
fn the_second_life_limb_needs_no_date_and_no_declaration() {
    // Art. 77(7) gives such a battery a new passport, whose placing date falls
    // after its first one. Without this limb every second-life passport placed
    // from August 2028 would owe a report its operator is not required to write.
    for placed in [None, Some(DAY_BEFORE), Some(DUE_DILIGENCE_PASSPORT_FROM)] {
        for operator in [None, Some(OperatorScope::Subject)] {
            assert_eq!(
                due_diligence_scope(
                    placed,
                    DueDiligenceSecondLife::PlacedBeforeOperations,
                    operator
                ),
                DueDiligenceScope::ExemptSecondLife,
                "{placed:?} {operator:?}"
            );
        }
    }
}

#[test]
fn the_wire_spelling_round_trips_and_nothing_else_parses() {
    for scope in [
        OperatorScope::Subject,
        OperatorScope::BelowTurnoverThreshold,
    ] {
        assert_eq!(OperatorScope::from_wire(scope.wire_str()), Some(scope));
    }
    for bad in ["", "Subject", "below", "exempt", "belowturnoverthreshold"] {
        assert_eq!(OperatorScope::from_wire(bad), None, "{bad:?}");
    }
}

/// Only the two cases that one more fact would settle are undetermined.
#[test]
fn only_a_missing_fact_leaves_the_duty_undetermined() {
    for (scope, undetermined) in [
        (DueDiligenceScope::ExemptSecondLife, false),
        (DueDiligenceScope::PlacingDateUnknown, true),
        (DueDiligenceScope::NotYetBinding, false),
        (DueDiligenceScope::OperatorScopeUndeclared, true),
        (DueDiligenceScope::ExemptBelowTurnoverThreshold, false),
        (DueDiligenceScope::Required, false),
    ] {
        assert_eq!(scope.is_undetermined(), undetermined, "{scope:?}");
    }
}
