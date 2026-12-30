//! [`DisclosureSet`] — the classes one view of a passport shows.

use std::fmt;

use super::class::{DISCLOSURE_ORDER, Disclosure};

/// The classes one view of a passport shows. [`Disclosure::Public`] is always one of them.
///
/// Every view is made for a set and not for a kind of reader. Which set a reader gets is
/// decided per product group, by [`ProductGroup::classes_for`](crate::ProductGroup::classes_for),
/// because the act of a group decides it. When an act names another reader, that table changes
/// and nothing that makes, signs or serves a view does.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct DisclosureSet(u16);

impl DisclosureSet {
    /// What everybody sees, without a credential.
    pub const PUBLIC: Self = Self::of(&[]);

    /// The public class and `classes`.
    #[must_use]
    pub const fn of(classes: &[Disclosure]) -> Self {
        let mut bits = Self::bit(Disclosure::Public);
        let mut at = 0;
        while at < classes.len() {
            bits |= Self::bit(classes[at]);
            at += 1;
        }
        Self(bits)
    }

    /// Whether a view for this set shows a field of class `disclosure`.
    #[must_use]
    pub const fn contains(self, disclosure: Disclosure) -> bool {
        self.0 & Self::bit(disclosure) != 0
    }

    /// The classes, in the order of the points of Annex XIII.
    pub fn classes(self) -> impl Iterator<Item = Disclosure> {
        DISCLOSURE_ORDER
            .iter()
            .copied()
            .filter(move |class| self.contains(*class))
    }

    /// The name of this set: the classes' tokens in Annex XIII order, joined with `+`, such as
    /// `public+restricted`.
    ///
    /// **This is how durable artefacts are keyed, and it must never be the name of a reader.**
    /// Who may read what follows from the act of a product group, and such an act can still
    /// change it. A signature or audit row named after a kind of reader would have to be
    /// migrated that day. One named by the classes it covers keeps meaning what it always
    /// meant.
    #[must_use]
    pub fn key(self) -> String {
        self.classes()
            .map(Disclosure::token)
            .collect::<Vec<_>>()
            .join("+")
    }

    const fn bit(class: Disclosure) -> u16 {
        1 << class as u16
    }
}

impl fmt::Debug for DisclosureSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DisclosureSet({})", self.key())
    }
}
