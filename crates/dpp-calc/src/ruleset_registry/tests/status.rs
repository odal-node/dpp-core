//! What the calculator map says on the days a ruleset begins and ends.

use super::super::*;
use crate::ruleset::Effectivity;

/// The first and the last day of a ruleset are both days it can be used on.
#[test]
fn an_entry_changes_status_the_day_before_a_ruleset_begins_and_the_day_after_it_ends() {
    let mut ended = 0;
    for entry in product_group_calculator_map() {
        let CalculatorImpl::Ruleset(id) = entry.implementation else {
            continue;
        };
        let ruleset = all_rulesets()
            .iter()
            .find(|r| r.id().0 == id)
            .expect("an entry names a ruleset this build has");
        let Effectivity::InForce { from, until } = ruleset.effectivity() else {
            continue;
        };

        let before = from.pred_opt().expect("a day before");
        assert!(
            matches!(
                entry.status_on(before),
                CalculatorStatus::NotYetEffective { from: starts, .. } if starts == *from
            ),
            "{id}"
        );
        assert!(
            matches!(entry.status_on(*from), CalculatorStatus::Active { .. }),
            "{id}"
        );
        if let Some(until) = until {
            ended += 1;
            let after = until.succ_opt().expect("a day after");
            assert!(
                matches!(entry.status_on(*until), CalculatorStatus::Active { .. }),
                "{id}"
            );
            assert!(
                matches!(
                    entry.status_on(after),
                    CalculatorStatus::Expired { until: last, .. } if last == *until
                ),
                "{id}"
            );
        }
    }
    assert!(ended > 0, "no ruleset in the map has a last day to check");
}
