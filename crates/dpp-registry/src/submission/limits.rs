//! The bounds a submission is held to, and what backs each of them.
//!
//! 📄 The item count, the identifier lengths and the header lengths are stated in
//! the Commission's published *DPP Registry Service API* 2.0.0.
//!
//! 📄 The size of a request body is stated beside it, in the *DPP Registry API
//! Integration Guide for Economic Operators* v1.1 (2026-12-18), chapter 3.4. The
//! API document has the refusal (413) and no number.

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

/// The largest request body the registry's API accepts, in bytes.
///
/// 📄 Published in the API Integration Guide as 10 MB. It does not say whether
/// that is 10 000 000 bytes or 10 485 760. This is the smaller, so a body that
/// fits here fits under either reading.
///
/// The file upload of the registry's web interface has a limit of its own, and
/// this is not it.
///
/// # Nothing here enforces it, and that is deliberate
///
/// The limit is on the body as sent. A [`RegistrationSubmission`](super::RegistrationSubmission) does not
/// know its own encoding, pretty-printed or not, so a byte count taken here would
/// measure a guess at what the caller will send. Enforcement belongs to whatever
/// serialises, which is why [`fits_body_limit`] takes the encoded size rather
/// than the submission.
pub const MAX_SUBMISSION_BYTES: u64 = 10_000_000;

/// Whether an encoded submission fits the registry's limit on a request body.
///
/// Exists so the comparison is written once. The inclusivity is the part worth
/// not re-deriving per caller: the guide refuses a body that exceeds the maximum,
/// so exactly [`MAX_SUBMISSION_BYTES`] is accepted and one byte more is not.
///
/// Takes the size rather than the submission because only the caller knows what
/// it encoded — see [`MAX_SUBMISSION_BYTES`].
#[must_use]
pub fn fits_body_limit(encoded_bytes: u64) -> bool {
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
