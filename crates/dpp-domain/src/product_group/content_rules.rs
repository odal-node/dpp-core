//! [`MandatoryContent`] — what an act has a passport state before its first publish.

use chrono::NaiveDate;

use crate::field_error::FieldError;

/// The content rules of a product group whose act lists what a passport has to carry.
///
/// A group answers [`ProductGroupPayload::mandatory_content`](super::ProductGroupPayload::mandatory_content)
/// with these when its act has such a list, and the passport asks them without knowing
/// which group it is. `placed_on_market` is the passport's own date: which law governs a
/// product follows from the day it was placed on the market.
pub trait MandatoryContent {
    /// The refusal for a placing date that the data states as well, and differently.
    fn placing_date_conflict(&self, placed_on_market: Option<NaiveDate>) -> Option<FieldError>;

    /// Whether the act can be shown to ask no passport for this product.
    ///
    /// "Can be shown": a fact that is absent, or stated twice with two values, shows
    /// nothing, and the answer is `false`.
    fn owes_no_passport(&self, placed_on_market: Option<NaiveDate>) -> bool;

    /// Every refusal the content itself calls for: a field that is owed and absent, one
    /// that is not to be filled, and a fact without which neither can be told.
    fn content_errors(&self, placed_on_market: Option<NaiveDate>) -> Vec<FieldError>;
}
