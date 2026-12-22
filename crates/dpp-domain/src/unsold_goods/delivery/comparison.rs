//! [`compare_deliveries`] — a year's documents against the disclosed totals.
//!
//! ✅ COMPLIANCE-PIN: Impl. Reg. (EU) 2026/2 Arts. 4 and 5(1) and Annex III, "Verification
//! of the disclosed number or weight of products" (OJ L, 10.2.2026). Read against the
//! Official Journal text.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize, Serializer};

use super::document::CitedDocument;
use super::figure::DeliveryFigure;
use super::totals::DisclosedTotals;

/// The share of the disclosed figure a difference stays under: 10 %.
///
/// Impl. Reg. (EU) 2026/2 Annex III, "Verification of the disclosed number or weight
/// of products": "If the difference between the disclosed number or weight of
/// discarded products and the number calculated from the documentation received is
/// less than 10 % of the disclosed number of discarded products, the economic
/// operator is considered as complying with the disclosure requirement."
pub const TOLERANCE_PERCENT: u64 = 10;

/// One figure, disclosed and documented.
///
/// The figure is units, or grams where it is the weight.
///
/// Written as JSON it also carries what its methods answer, as `difference`, `share`
/// (absent where [`Self::share`] is `None`) and `isWithinTolerance`, so that a reader
/// does not work the 10 % rule out again. Reading takes the three figures and ignores
/// those answers, so an altered answer cannot come back in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FigureComparison {
    /// What the disclosure states.
    pub disclosed: u64,
    /// The sum of what the documents state, counting each document once.
    pub documented: u64,
    /// How many documents state this figure. Documents that state only the other
    /// figure, or neither, are not in it and add nothing to [`Self::documented`].
    pub documents: usize,
}

impl FigureComparison {
    /// The difference between the two figures, whichever is larger.
    ///
    /// Annex III speaks of "the difference" and does not say which way it must run,
    /// so documents showing more than was disclosed and documents showing less are
    /// judged alike.
    #[must_use]
    pub fn difference(&self) -> u64 {
        self.disclosed.abs_diff(self.documented)
    }

    /// The difference as a fraction of the disclosed figure: `0.1` is 10 %.
    ///
    /// `None` where nothing was disclosed, which a share of nothing cannot be
    /// taken of.
    #[must_use]
    pub fn share(&self) -> Option<f64> {
        if self.disclosed == 0 {
            return None;
        }
        // Approximate above 2^53, which no count of products reaches.
        Some(self.difference() as f64 / self.disclosed as f64)
    }

    /// Whether the difference is under [`TOLERANCE_PERCENT`] of the disclosed figure.
    ///
    /// Strictly under: the act says "less than 10 %", so a difference of exactly 10 %
    /// is outside. Two equal figures are within it, a disclosed zero included, where
    /// no share can be taken.
    #[must_use]
    pub fn is_within_tolerance(&self) -> bool {
        let difference = self.difference();
        difference == 0
            || u128::from(difference) * 100
                < u128::from(self.disclosed) * u128::from(TOLERANCE_PERCENT)
    }
}

impl Serialize for FigureComparison {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        /// The three figures and the three answers.
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Written {
            disclosed: u64,
            documented: u64,
            documents: usize,
            difference: u64,
            #[serde(skip_serializing_if = "Option::is_none")]
            share: Option<f64>,
            is_within_tolerance: bool,
        }

        Written {
            disclosed: self.disclosed,
            documented: self.documented,
            documents: self.documents,
            difference: self.difference(),
            share: self.share(),
            is_within_tolerance: self.is_within_tolerance(),
        }
        .serialize(serializer)
    }
}

/// What a year's delivery documents say against the disclosed totals.
///
/// A figure outside the tolerance is a finding for the discloser, not an invalid
/// value: nothing here refuses a disclosure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[must_use]
pub struct DeliveryComparison {
    /// How many distinct documents were given.
    pub documents: usize,
    /// How many of them state neither units nor weight. They are counted here and
    /// nowhere else: a document that says nothing is not a document that says zero.
    pub without_figure: usize,
    /// The units, against the disclosed number. `None` where no document states
    /// units, so that nothing is compared and no total of zero is invented.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<FigureComparison>,
    /// The weight in grams, against the disclosed weight in grams (the disclosed
    /// kilogrammes times 1000). `None` where no document states a weight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<FigureComparison>,
    /// Documents given more than once with figures that disagree. Each is counted
    /// once, with the figure its first citation gave.
    pub conflicting_documents: Vec<String>,
}

/// Compare a year's delivery documents with the totals the disclosure states.
///
/// Impl. Reg. (EU) 2026/2 Annex III, "Verification of the disclosed number or weight
/// of products": the authority requests "documentation demonstrating the delivery of
/// unsold consumer products to waste treatment operators per financial year", and
/// compares the disclosed number or weight with the number calculated from it.
///
/// - **Both figures are compared.** The act compares "the disclosed number or weight"
///   with "the number calculated from the documentation received", against 10 % of
///   "the disclosed number", and does not say how a weight is measured against that.
///   So units and weight each get a comparison and a verdict, and the caller reads
///   both.
/// - **Each document counts once**, however many records cite it and however many
///   times it is listed, by [`CitedDocument::id`].
/// - **A document that states no figure is counted, not added.** A figure a document
///   does not state is absent from the sum, so a partial year of figures shows as a
///   difference with [`FigureComparison::documents`] telling how many documents
///   stood behind it.
///
/// `documents` is the year's: which documents belong to which financial year is the
/// caller's to say.
pub fn compare_deliveries(
    disclosed: DisclosedTotals,
    documents: &[CitedDocument],
) -> DeliveryComparison {
    let mut figures: BTreeMap<&str, DeliveryFigure> = BTreeMap::new();
    let mut conflicting = BTreeSet::new();
    for cited in documents {
        match figures.entry(cited.id.as_str()) {
            Entry::Vacant(slot) => {
                slot.insert(cited.figure);
            }
            Entry::Occupied(first) => {
                if *first.get() != cited.figure {
                    conflicting.insert(cited.id.clone());
                }
            }
        }
    }

    let compare = |disclosed: u64, stated: Vec<u64>| {
        (!stated.is_empty()).then(|| FigureComparison {
            disclosed,
            documented: stated.iter().fold(0, |sum, n| u64::saturating_add(sum, *n)),
            documents: stated.len(),
        })
    };

    DeliveryComparison {
        documents: figures.len(),
        without_figure: figures.values().filter(|f| f.states_nothing()).count(),
        units: compare(
            disclosed.units,
            figures.values().filter_map(|f| f.units).collect(),
        ),
        weight: compare(
            disclosed.weight_kg.saturating_mul(1000),
            figures.values().filter_map(|f| f.grams).collect(),
        ),
        conflicting_documents: conflicting.into_iter().collect(),
    }
}
