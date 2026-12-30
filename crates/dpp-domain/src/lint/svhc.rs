//! The check of declared substances of very high concern, whatever the product.

use super::convert::convert;
use crate::plausibility::LintFinding;
use crate::product_group::ProductGroupData;

/// Substance-of-very-high-concern lints, for any product group whose schema
/// carries a declaration.
///
/// Outside the product-group match on purpose: REACH Art. 33 reaches every
/// article, so this runs on all five groups that declare substances rather than
/// being repeated in five arms — four of which have no pack of their own and
/// would otherwise have to grow one to get this check.
///
/// The list is the compiled-in baseline. Nothing here yet supplies another one;
/// [`dpp_rules::check_svhc_declarations`] takes it as a parameter so that a
/// caller can, and the findings state which list ran so a reader can tell.
pub(super) fn svhc_lints(data: &ProductGroupData) -> Vec<LintFinding> {
    let Some(substances) = data.svhc_substances() else {
        return Vec::new();
    };
    let inputs: Vec<dpp_rules::SvhcInput<'_>> = substances
        .iter()
        .map(|s| dpp_rules::SvhcInput {
            cas_number: &s.cas_number,
            substance_name: &s.substance_name,
            concentration_pct: s.concentration_pct,
        })
        .collect();
    dpp_rules::lint::svhc::lint_svhc_declarations(&inputs, &dpp_rules::CandidateList::embedded())
        .into_iter()
        .map(convert)
        .collect()
}
