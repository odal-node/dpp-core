//! The entries of every product group, together.

use super::entry::ProductGroupCalculatorEntry;
use super::{battery, electronics};

/// Complete map of all product group–methodology–implementation triples known to this
/// build.
///
/// Suitable for CLI status displays, API responses, and automated
/// compliance-readiness checks. Call [`ProductGroupCalculatorEntry::status_on`] to
/// resolve an entry against a date.
pub fn product_group_calculator_map() -> impl Iterator<Item = &'static ProductGroupCalculatorEntry>
{
    [electronics::ENTRIES, battery::ENTRIES]
        .into_iter()
        .flatten()
}
