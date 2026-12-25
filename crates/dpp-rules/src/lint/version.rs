//! The version of the lint pack.

/// Version of this crate's lint pack. Bump whenever a lint is added, removed,
/// or its trigger condition changes — callers surface this alongside
/// findings so a consumer can tell which pack produced them.
///
/// 1.1.0 adds the three [`svhc`](super::svhc) lints. They are the first pack that is not
/// scoped to one product group: REACH Art. 33 reaches every article, so the
/// lints run wherever a payload declares substances rather than under a single
/// product group's arm.
///
/// 1.2.0 adds the four [`unsold_goods::lint_discard_record`](super::unsold_goods::lint_discard_record) lints, the first
/// that read one discard rather than a whole disclosure, and a financial-year
/// ordering lint to [`unsold_goods::lint_unsold_goods`](super::unsold_goods::lint_unsold_goods). A line with no
/// derogation no longer reads as a point (h) claim.
///
/// 1.3.0 adds [`remaining_capacity_fade_mismatch`](super::battery::remaining_capacity_fade_mismatch)
/// and [`remaining_capacity_ah_mismatch`](super::battery::remaining_capacity_ah_mismatch), and
/// [`energy_capacity_mismatch`](super::battery::energy_capacity_mismatch) reads `ratedCapacityKwh`
/// where `ratedEnergyWh` is absent.
pub const LINT_PACK_VERSION: &str = "1.3.0";
