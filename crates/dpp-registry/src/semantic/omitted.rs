//! [`Omitted`] — a Commission element a projection leaves out, and why.

use super::AccessLevel;

/// A Commission element the projection does not emit.
///
/// Left out, never filled: the reason names what core does not hold, or the open
/// question the element waits on. A projected document therefore never carries a
/// value the passport did not state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Omitted {
    /// The element's key, as a path from the root of its document, for example
    /// `batteryIdentification.productNumber`.
    pub element: &'static str,
    /// The access level whose document the element belongs to.
    pub level: AccessLevel,
    /// Why the element is absent.
    pub reason: &'static str,
}
