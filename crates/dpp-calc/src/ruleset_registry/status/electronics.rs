//! What this build can calculate for electronics.

use super::entry::ProductGroupCalculatorEntry;
use super::implementation::CalculatorImpl;

pub(super) const ENTRIES: &[ProductGroupCalculatorEntry] = &[
    ProductGroupCalculatorEntry {
        product_group_key: "electronics",
        product_category: "smartphone-tablet",
        // The enacted EU 2023/1669 Annex IV index, the class on the energy label.
        methodology: "repairability-index",
        implementation: CalculatorImpl::Ruleset("eu-2023-1669-repairability-index"),
    },
    ProductGroupCalculatorEntry {
        product_group_key: "electronics",
        product_category: "smartphone-tablet",
        // Non-regulatory: a simplified heuristic beside the enacted index above.
        // Its output is a heuristic band, not a class.
        methodology: "repairability-heuristic",
        implementation: CalculatorImpl::Ruleset("repairability-heuristic-v1"),
    },
    ProductGroupCalculatorEntry {
        product_group_key: "electronics",
        product_category: "laptop",
        methodology: "repairability-heuristic",
        implementation: CalculatorImpl::Ruleset("laptop-repairability"),
    },
    ProductGroupCalculatorEntry {
        product_group_key: "electronics",
        product_category: "displays",
        methodology: "repairability-heuristic",
        implementation: CalculatorImpl::Ruleset("displays-repairability"),
    },
    ProductGroupCalculatorEntry {
        product_group_key: "electronics",
        product_category: "washing-machine",
        methodology: "repairability-heuristic",
        implementation: CalculatorImpl::Ruleset("washing-machine-repairability"),
    },
];
