//! [`ProductGroupCalculatorEntry`] — one methodology for one product category, and whether
//! it can be used.

use chrono::NaiveDate;

use super::availability::CalculatorStatus;
use super::implementation::CalculatorImpl;
use crate::ruleset::Effectivity;
use crate::ruleset_registry::all_rulesets;

pub struct ProductGroupCalculatorEntry {
    /// ProductGroup key from the `ProductGroupCatalog` (e.g. `"electronics"`, `"battery"`).
    pub product_group_key: &'static str,
    /// Product category within the product group (e.g. `"smartphone-tablet"`).
    pub product_category: &'static str,
    /// Methodology identifier (e.g. `"repairability-heuristic"`, `"co2e-pef"`).
    pub methodology: &'static str,
    /// What implements this pair. Status is derived from it.
    pub implementation: CalculatorImpl,
}

impl ProductGroupCalculatorEntry {
    /// Status for a product whose governing law was fixed on `law_in_force_on`.
    ///
    /// Takes the date rather than reading the clock: a readiness view for
    /// "today" and a readiness view for a product placed on the market in 2030
    /// are different questions, and the caller knows which it is asking.
    #[must_use]
    pub fn status_on(&self, law_in_force_on: NaiveDate) -> CalculatorStatus {
        let ruleset_id = match self.implementation {
            CalculatorImpl::ReportingOnly => return CalculatorStatus::ReportingOnly,
            CalculatorImpl::NotImplemented => return CalculatorStatus::NotImplemented,
            CalculatorImpl::Ruleset(id) => id,
        };

        let Some(ruleset) = all_rulesets().iter().find(|r| r.id().0 == ruleset_id) else {
            return CalculatorStatus::UnknownRuleset { ruleset_id };
        };

        match ruleset.effectivity() {
            Effectivity::Pending { empowerment, .. } => CalculatorStatus::AwaitingInstrument {
                ruleset_id,
                empowerment,
            },
            Effectivity::InForce { from, until } => {
                if law_in_force_on < *from {
                    CalculatorStatus::NotYetEffective {
                        ruleset_id,
                        from: *from,
                    }
                } else if let Some(until) = until
                    && law_in_force_on > *until
                {
                    CalculatorStatus::Expired {
                        ruleset_id,
                        until: *until,
                    }
                } else {
                    CalculatorStatus::Active { ruleset_id }
                }
            }
        }
    }
}
