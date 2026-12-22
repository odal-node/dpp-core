//! [`DppStatus`] — what the header says about the state of a passport.

use serde::Serialize;

use crate::status::PassportStatus;

/// The `dppStatus` of a passport's header.
///
/// EN 18223:2026 Table 1 makes it a string, gives `active`, `inactive`, `archived`
/// and `invalid` as examples, and leaves room for values a legal act provides.
/// Which [`PassportStatus`] reads as which is this crate's own choice, made in
/// [`of`](Self::of) alone. `invalid` is not produced, since no state here means it.
///
/// `archived` is the standard's example value for a passport that is finished. It
/// is not EN 18221:2026 clause 4.2 archiving, which keeps past versions of a
/// passport that is still in force: see [`PassportStatus`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum DppStatus {
    /// The passport is published.
    Active,
    /// The passport is suspended, or its product has reached end of life.
    Inactive,
    /// The passport is retired, or a newer version has replaced it.
    Archived,
}

impl DppStatus {
    /// The header's status for `status`, or `None` for a draft, which has no
    /// header.
    #[must_use]
    pub fn of(status: &PassportStatus) -> Option<Self> {
        match status {
            PassportStatus::Draft => None,
            PassportStatus::Published => Some(Self::Active),
            PassportStatus::Suspended | PassportStatus::Deactivated => Some(Self::Inactive),
            PassportStatus::Retired | PassportStatus::Superseded => Some(Self::Archived),
        }
    }
}
