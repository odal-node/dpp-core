//! What this build can calculate for batteries.

use super::entry::ProductGroupCalculatorEntry;
use super::implementation::CalculatorImpl;

pub(super) const ENTRIES: &[ProductGroupCalculatorEntry] = &[
    ProductGroupCalculatorEntry {
        product_group_key: "battery",
        product_category: "all",
        methodology: "co2e-pef",
        implementation: CalculatorImpl::Ruleset("co2e-cradle-to-gate"),
    },
    ProductGroupCalculatorEntry {
        product_group_key: "battery",
        product_category: "all",
        methodology: "co2e-battery-regulation-art7",
        // No CfbRuleset impl exists — gated on the Art. 7(1) methodology
        // delegated act and a licensed factor dataset. See co2e::cfb.
        implementation: CalculatorImpl::NotImplemented,
    },
    // Art. 8 minimum recycled shares. The product category is the Art. 8
    // scope bucket, not `batteryType` — see `resolve_recycled_content`.
    // Both phases are `NotYetEffective` today and will stay so for years;
    // that is derived from each ruleset's own `Effectivity`, not asserted
    // here, so it turns over on its own when the date arrives.
    ProductGroupCalculatorEntry {
        product_group_key: "battery",
        product_category: "industrial-ev-sli",
        methodology: "recycled-content-art8",
        implementation: CalculatorImpl::Ruleset("battery-recycled-content-art8-2"),
    },
    ProductGroupCalculatorEntry {
        product_group_key: "battery",
        product_category: "lmt",
        // Art. 8(2) never reaches LMT batteries, so their first — and only —
        // phase is Art. 8(3).
        methodology: "recycled-content-art8",
        implementation: CalculatorImpl::Ruleset("battery-recycled-content-art8-3"),
    },
];
