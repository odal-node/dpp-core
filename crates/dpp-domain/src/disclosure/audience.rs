//! [`Audience`] — the kind of reader a credential attests.

use serde::{Deserialize, Serialize};

/// The kind of reader a credential attests, after the three that Article 77(2) of
/// Regulation (EU) 2023/1542 names.
///
/// It decides **who may issue** a credential, and nothing else: whoever may attest a repairer
/// may not for that reason attest an authority. It does not decide what a reader sees. A
/// purchaser and a repairer both have a legitimate interest, in different data, so that is
/// [`ProductGroup::classes_for`](crate::ProductGroup::classes_for), asked with the role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Audience {
    /// Anyone, with no credential. Art. 77(2)(a).
    Public,
    /// Somebody with a legitimate interest, such as a repairer or the purchaser.
    /// Art. 77(2)(c).
    LegitimateInterest,
    /// A public authority or a notified body. Art. 77(2)(b).
    Authority,
}
