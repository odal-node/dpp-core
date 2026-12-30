//! The refusal of data a strategy is not for.

use crate::compliance::{ComplianceError, ComplianceErrorKind};
use crate::product_group::ProductGroupData;

/// The error for a strategy handed data for a different product group.
///
/// A dispatch bug rather than bad user input, but it is reported as
/// [`ComplianceErrorKind::InvalidInput`](crate::compliance::ComplianceErrorKind::InvalidInput) because from the strategy's position
/// that is exactly what it received, and because the alternative — panicking on
/// a mismatch — would make a routing mistake in a host take the process down.
pub(super) fn wrong_product_group(expected: &str, got: &ProductGroupData) -> ComplianceError {
    if let ProductGroupData::Unread {
        product_group,
        reason,
        ..
    } = got
    {
        return ComplianceError {
            kind: ComplianceErrorKind::InvalidInput,
            message: format!(
                "{expected} strategy did not evaluate unread {} data: {reason}",
                product_group.catalog_key()
            ),
        };
    }
    ComplianceError {
        kind: ComplianceErrorKind::InvalidInput,
        message: format!(
            "{expected} strategy received {} data",
            got.product_group().catalog_key()
        ),
    }
}
