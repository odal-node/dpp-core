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
    ///
    /// [`Disclosure::Restricted`] has its four parts in it, so a set with it and a part of it is
    /// the set without that part: one view has one name.
    #[must_use]
    pub const fn of(classes: &[Disclosure]) -> Self {
        let mut bits = Self::bit(Disclosure::Public);
        let mut at = 0;
        while at < classes.len() {
            bits |= Self::bit(classes[at]);
            at += 1;
        }
        if bits & Self::bit(Disclosure::Restricted) != 0 {
            bits &= !Self::PARTS_OF_RESTRICTED;
        }
        Self(bits)
    }

    /// Whether a view for this set shows a field of class `disclosure`.
    #[must_use]
    pub const fn contains(self, disclosure: Disclosure) -> bool {
        let through_the_whole = if disclosure.is_part_of_restricted() {
            Self::bit(Disclosure::Restricted)
        } else {
            0
        };
        self.0 & (Self::bit(disclosure) | through_the_whole) != 0
    }

    /// The classes, in the order of the points of Annex XIII. [`Disclosure::Restricted`] stands
    /// for its four parts, which are not listed beside it.
    pub fn classes(self) -> impl Iterator<Item = Disclosure> {
        DISCLOSURE_ORDER
            .iter()
            .copied()
            .filter(move |class| self.0 & Self::bit(*class) != 0)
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

    const PARTS_OF_RESTRICTED: u16 = Self::bit(Disclosure::Composition)
        | Self::bit(Disclosure::Parts)
        | Self::bit(Disclosure::Dismantling)
        | Self::bit(Disclosure::Safety);

    const fn bit(class: Disclosure) -> u16 {
        1 << class as u16
    }
}

impl fmt::Debug for DisclosureSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DisclosureSet({})", self.key())
    }
}
