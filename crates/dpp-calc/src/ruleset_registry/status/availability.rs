//! [`CalculatorStatus`] — whether a calculator can be used on a date.

use chrono::NaiveDate;

/// Whether a calculator can be used for a product whose law was fixed on a
/// given date.
#[derive(Debug, Clone, PartialEq)]
pub enum CalculatorStatus {
    /// Implemented and in force on the queried date.
    Active { ruleset_id: &'static str },
    /// Implemented, in force, but only from a later date than the one queried.
    NotYetEffective {
        ruleset_id: &'static str,
        from: NaiveDate,
    },
    /// Implemented, but the instrument that would date it has not entered into
    /// force, so it has no application date at all.
    AwaitingInstrument {
        ruleset_id: &'static str,
        empowerment: &'static str,
    },
    /// Implemented, but its effective period has ended.
    Expired {
        ruleset_id: &'static str,
        until: NaiveDate,
    },
    /// No ruleset is implemented for this methodology.
    NotImplemented,
    /// No quantitative methodology is mandated.
    ReportingOnly,
    /// The entry names a ruleset id that no longer exists in `all_rulesets()`.
    /// Surfaced rather than panicked so a status view degrades loudly instead of
    /// dying; the drift guard in the test module fails on it.
    UnknownRuleset { ruleset_id: &'static str },
}
