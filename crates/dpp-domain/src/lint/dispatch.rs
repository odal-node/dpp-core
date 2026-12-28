//! Which plausibility checks run on a product group's data.

use chrono::{DateTime, Utc};

use super::{battery, svhc, textile};
use crate::plausibility::{LintFinding, LintSeverity};
use crate::product_group::ProductGroupData;

/// Every lint that applies to this payload: its product group's own pack, plus
/// the cross-group checks that apply wherever the relevant field exists.
/// An [`Unread`](ProductGroupData::Unread) payload yields one explicit
/// `not evaluated` notice rather than an empty findings list. The notice does not repeat the
/// `reason`, which can quote a value that a reader of the notice may not see.
#[must_use]
pub fn lint_product_group_data(data: &ProductGroupData, as_of: DateTime<Utc>) -> Vec<LintFinding> {
    if let ProductGroupData::Unread { .. } = data {
        return vec![LintFinding {
            code: "product_group_data.unread".to_owned(),
            field: "/productGroupData".to_owned(),
            severity: LintSeverity::Notice,
            message:
                "not evaluated: this build could not deserialize the stored payload as typed data"
                    .to_owned(),
        }];
    }
    let mut findings = product_group_lints(data, as_of);
    findings.extend(svhc::svhc_lints(data));
    findings
}

/// The checks of the product group's own. A group without any yields no findings.
fn product_group_lints(data: &ProductGroupData, as_of: DateTime<Utc>) -> Vec<LintFinding> {
    match data {
        ProductGroupData::Battery(b) => battery::lint_battery(b, as_of),
        ProductGroupData::Textile(t) => textile::lint_textile(t),
        _ => Vec::new(),
    }
}
