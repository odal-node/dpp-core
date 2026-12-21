//! What becomes of a *submission*, as distinct from what becomes of a *record*.
//!
//! # Two different questions, previously one enum
//!
//! [`RegistryStatusCode`](crate::RegistryStatusCode) answers *"what is the
//! state of this registered passport?"* — registered, suspended, deactivated.
//! That is a property of a DPP that exists in the registry.
//!
//! [`SubmissionOutcome`] answers *"what happened to the request I sent?"* — it
//! is still validating, it succeeded, it failed. That is a property of an
//! **act of submitting**, which may carry many passports and may fail as a
//! whole.
//!
//! Collapsing the two loses the case that motivates the distinction: a
//! submission of a hundred passports that fails validation produces **no
//! records at all**, so there is nothing for a record status to describe, and
//! the only thing a caller can hold on to is the correlation identifier the
//! registry returned. A single enum forces that state to be expressed as a
//! per-passport status that the registry never assigned.
//!
//! # Provenance
//!
//! 📄 The task's status and business result, the task types, the item limit and
//! the all-or-nothing rule are **published** in the Commission's *DPP Registry
//! Service API* and *DPP Activity Dashboard Service API*, both 2.0.0. So are the
//! replies a caller reads: [`AcceptedOperation`] for an accepted submission, then
//! [`RegistryTask`] and a [`Page`] of [`RegistryTaskItem`] for its task.
//!
//! 👁️ The per-passport result types are older than those documents. They are
//! shaped after what the registry's web client reads, and are not the published
//! reply.

mod accepted_operation;
mod batch;
mod error_codes;
mod limits;
mod operation;
mod outcome;
mod page;
mod passport_outcome;
mod passport_result;
mod receipt;
mod task;
#[cfg(test)]
mod tests;

pub use accepted_operation::AcceptedOperation;
pub use batch::RegistrationSubmission;
pub use error_codes::REGISTRATION_ERROR_CODES;
pub use limits::{
    MAX_CORRELATION_ID_CHARS, MAX_IDEMPOTENCY_KEY_CHARS, MAX_ITEM_IDENTIFIER_CHARS,
    MAX_PASSPORTS_PER_SUBMISSION, MAX_PRODUCT_IDENTIFIER_CHARS, MAX_SUBMISSION_BYTES,
    fits_file_limit,
};
pub use operation::SubmissionOperation;
pub use outcome::SubmissionOutcome;
pub use page::Page;
pub use passport_outcome::PassportOutcome;
pub use passport_result::PassportResult;
pub use receipt::SubmissionReceipt;
pub use task::{
    ItemOutcome, ProcessingInfo, RegistryTask, RegistryTaskItem, SubmissionItemData,
    SubmissionTaskData, TaskMessage, TaskOutcome, TaskType,
};
