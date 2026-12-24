//! The names an SD-JWT VC of a passport uses on the wire.

/// The media type of the Issuer-signed JWT, draft-28 clause 2.2.1.
///
/// `dc+sd-jwt`, not `vc+sd-jwt`: the transitional allowance for the older value
/// was **removed** in -19 and is still absent from -28, so emitting it would now be
/// wrong rather than merely dated.
pub const TYP: &str = "dc+sd-jwt";

/// The claim a credential holds its passport under, and the only place a
/// passport's members appear. See "Where the passport sits" in the docs of [the module](super).
pub const PASSPORT_CLAIM: &str = "passport";
