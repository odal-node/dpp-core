//! [`CalculatorImpl`] — what implements a methodology.

/// What implements a product group–methodology pair, if anything.
#[derive(Debug, Clone, PartialEq)]
pub enum CalculatorImpl {
    /// Implemented by the ruleset with this id. Whether it is in force is read
    /// from that ruleset and never restated here.
    Ruleset(&'static str),
    /// The regulation imposes reporting or prohibition duties but mandates no
    /// quantitative methodology — there is nothing to calculate.
    ReportingOnly,
    /// A methodology exists in law but no ruleset is implemented yet. Distinct
    /// from `ReportingOnly`: this one is work outstanding, not work absent.
    NotImplemented,
}
