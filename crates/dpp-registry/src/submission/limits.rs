//! The bounds a submission is held to, and what backs each of them.
//!
//! 📄 The item count, the identifier lengths and the header lengths are stated in
//! the Commission's published *DPP Registry Service API* 2.0.0.
//!
//! 👁️ The file size is not. It comes from the User Guide for Economic Operators
//! v1.02 (2026-08-24), chapter 6, which describes the web interface's file
//! upload, and the published API takes no files. It can refuse a body as too
//! large (413) and states no number.

/// The most passports one submission may carry.
///
/// 📄 Published as `maxItems: 100` on `submissionItems`.
pub const MAX_PASSPORTS_PER_SUBMISSION: usize = 100;

/// The longest batch or model identifier the registry accepts, in characters.
///
/// 📄 Published as the `maxLength` of `batchIdentifier` and `modelIdentifier`.
pub const MAX_ITEM_IDENTIFIER_CHARS: usize = 2000;

/// The longest idempotency key the registry accepts, in characters.
///
/// 📄 Published as the `maxLength` of the
/// [`IDEMPOTENCY_KEY_HEADER`](crate::IDEMPOTENCY_KEY_HEADER).
pub const MAX_IDEMPOTENCY_KEY_CHARS: usize = 128;

/// The longest correlation identifier the registry accepts, in characters.
///
/// 📄 Published as the `maxLength` of the
/// [`CORRELATION_ID_HEADER`](crate::CORRELATION_ID_HEADER).
pub const MAX_CORRELATION_ID_CHARS: usize = 128;

/// The largest submission file the registry accepts, in bytes.
///
/// 👁️ User Guide v1.02: *"The file exceeds the maximum allowed size of 1 GB."*
///
/// 🚨 **The guide says "1 GB"; this is 1 GiB.** 1 073 741 824 against
/// 1 000 000 000 is a 7 % difference, and which one the registry means is not
/// stated. The binary reading is the common one for an upload limit and it is
/// still a reading — so the *observation* is the sentence, and the number is
/// ours. A submission between the two sizes is the case where that choice
/// decides the outcome.
///
/// # Nothing here enforces it, and that is deliberate
///
/// The limit is on an uploaded **file**. A [`RegistrationSubmission`](super::RegistrationSubmission) does not
/// know its own encoding — JSON or otherwise, pretty-printed or not, compressed
/// in transit or not — so a byte count taken here would measure a guess at what
/// the caller will send. Enforcement belongs to whatever serialises, which is
/// why [`fits_file_limit`] takes the encoded size rather than the submission.
pub const MAX_SUBMISSION_BYTES: u64 = 1_073_741_824;

/// Whether an encoded submission fits the registry's file limit.
///
/// Exists so the comparison is written once. The inclusivity is the part worth
/// not re-deriving per caller: the guide refuses a file that *"exceeds the
/// maximum allowed size"*, so exactly [`MAX_SUBMISSION_BYTES`] is accepted and
/// one byte more is not.
///
/// Takes the size rather than the submission because only the caller knows what
/// it encoded — see [`MAX_SUBMISSION_BYTES`].
#[must_use]
pub fn fits_file_limit(encoded_bytes: u64) -> bool {
    encoded_bytes <= MAX_SUBMISSION_BYTES
}

/// The longest unique product identifier the registry accepts, in characters.
///
/// 📄 Published as `maxLength: 2000`, beside `minLength: 8`.
///
/// 🚨 **This number has moved.** The User Guide v1.01 (2026-07-28) stated
/// **50**, which would have been shorter than any GS1 Digital Link this
/// workspace can build — a 65-character carrier URL, 77 with a batch segment —
/// and v1.02 stated 2000 within a month.
pub const MAX_PRODUCT_IDENTIFIER_CHARS: usize = 2000;
