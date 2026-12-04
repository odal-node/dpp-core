//! [`DeliveryFigure`] — what one delivery or reception document states.

use serde::{Deserialize, Serialize};

/// The figure a delivery or reception document states: a number of units, a weight,
/// or both, each optional.
///
/// # Beside the document, not inside the record
///
/// A delivery note often covers several discards, and one discard can rest on
/// several notes. A figure per record would have to split a note's total across the
/// discards it covers, which invents numbers; so the figure belongs to the document.
/// A host keeps it where it keeps the document and identifies the document itself
/// (see [`CitedDocument`](super::CitedDocument)); the type names no document.
///
/// # Why it exists
///
/// Impl. Reg. (EU) 2026/2 Annex III, "Verification of the disclosed number or weight
/// of products": the authority requests the delivery documentation "per financial
/// year" and compares "the number calculated from the documentation received" with
/// the disclosed one. A document that is an [`EvidenceKind`](crate::unsold_goods::EvidenceKind)
/// and a file carries no figure to calculate from.
///
/// # Weight in grams
///
/// As on [`DiscardedWeight`](crate::unsold_goods::DiscardedWeight): a note that
/// reads `12.5 kg` is kept exactly as 12 500 g, and the rounding to whole
/// kilogrammes that Annex I Section 2 asks of a disclosure is not applied to a
/// document.
///
/// # Optional, and absent is not zero
///
/// A document may state neither (`{}`). It then says nothing, and is counted as
/// stating no figure, not as stating zero. A document that states `0` units states a
/// figure, and a different one.
///
/// The type reads leniently and the schema is strict, as for a discard record: the
/// schema ([`DELIVERY_FIGURE_SCHEMA_KEY`](crate::unsold_goods::DELIVERY_FIGURE_SCHEMA_KEY))
/// is where a figure a host takes in is held to its shape.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryFigure {
    /// The number of units the document states, if it states one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<u64>,
    /// The weight the document states, in grams, if it states one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grams: Option<u64>,
}

impl DeliveryFigure {
    /// Whether the document states neither a number of units nor a weight.
    #[must_use]
    pub fn states_nothing(&self) -> bool {
        self.units.is_none() && self.grams.is_none()
    }
}
