//! The Apache-2.0 [`ComplianceStrategy`] implementations.
//!
//! Each one lifts the metrics a manufacturer supplied into a
//! [`ComplianceResult`] **verbatim**. None of them calculates, scores, or
//! decides anything: computing a determination is the job of the Wasm product group
//! plugins on the open-source path, or of a proprietary tier's own strategies.
//! Every result for readable data here therefore carries
//! [`ComplianceStatus::PassthroughNoValidation`](crate::compliance::ComplianceStatus::PassthroughNoValidation)
//! and no findings. Unread stored data is refused rather than receiving that result.
//!
//! # Why these exist rather than a single product group-agnostic passthrough
//!
//! [`ComplianceRegistry`](crate::ports::compliance::ComplianceRegistry) is the
//! seam a host swaps out wholesale;
//! [`ComplianceStrategy`] is the
//! seam it swaps out **one product group at a time**, which is the useful granularity:
//! a tier that computes a real battery determination still wants the passthrough
//! behaviour for every product group it does not model.
//!
//! That seam previously had no implementation anywhere — the trait was
//! published, documented as having two, and dispatched to by nothing. These are
//! those two, and [`PassthroughRegistry`](super::PassthroughRegistry) now
//! routes through them, so the extension point is exercised by the default
//! build rather than asserted by a doc comment.
//!
//! The three metric fields of a [`ComplianceResult`] belong to no product group and the
//! data types do, so each strategy states its own mapping, in its own file, rather than
//! leaving it to be inferred.
//!
//! [`ComplianceResult`]: crate::compliance::ComplianceResult
//! [`ComplianceStrategy`]: crate::ports::compliance::ComplianceStrategy

mod battery;
mod mismatch;
mod textile;

pub use battery::PassthroughBatteryStrategy;
pub use textile::PassthroughTextileStrategy;
