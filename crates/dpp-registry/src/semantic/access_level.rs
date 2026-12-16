//! [`AccessLevel`] — the access views the Commission's battery model splits a passport into.

/// One access view of the Commission's *DPP Registry – Semantic Data Artifacts* model.
///
/// The model publishes one document per subgroup and level. A document at a
/// restricted level is only read by the audiences its level names, which is why
/// a projection emits one document per level rather than one passport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccessLevel {
    /// Public: the passport's identity and the data every reader may see.
    Pub,
    /// Persons with a legitimate interest, notified bodies, market surveillance
    /// authorities and the Commission.
    Res1,
    /// Notified bodies, market surveillance authorities and the Commission.
    Res2,
    /// Persons with a legitimate interest, for one individual battery.
    Res3,
}

impl AccessLevel {
    /// Every level, in the order the model names them.
    pub const ALL: [Self; 4] = [Self::Pub, Self::Res1, Self::Res2, Self::Res3];

    /// The level's key in the model's file names: `pub`, `res1`, `res2` or `res3`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Pub => "pub",
            Self::Res1 => "res1",
            Self::Res2 => "res2",
            Self::Res3 => "res3",
        }
    }
}
