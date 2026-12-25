//! `dpp-registry` — EU Digital Product Passport Central Registry interface types.
//!
//! This crate models the data exchange with the EU Central Registry mandated by
//! ESPR Article 13. It provides request/response envelopes, error types, and
//! identifier structures.
//!
//! ⚠️ **Authentication is the least known part, and two things must not be
//! confused in it.** A token in front of the API fits the act: IR (EU)
//! 2026/1778 Art. 2(3) defines an *authentication token* for sessions and
//! delegated access between applications and the registry. Identity is
//! something else — the verified status of Art. 4, proved by qualified
//! electronic seal or qualified electronic attestation of attributes — and a
//! token proves none of it. The Commission's published OpenAPI documents require
//! a bearer token and do not say how one is obtained, so
//! [`RegistryEndpoint::token_endpoint`] and any exchange performed against it
//! are ours. **Do not treat them as an implementation target.**
//!
//! Routes, headers and the submission request follow the OpenAPI documents the
//! Commission published on 18 December 2026, and [`endpoint`] says for each route
//! whether it is published or ours. The body the API takes is
//! [`SubmissionRequest`]; [`RegistrationPayload`] models the registration data,
//! which holds more. An accepted submission is answered with
//! [`AcceptedOperation`], and its task is read as [`RegistryTask`] and
//! [`RegistryTaskItem`]. The registration record is read as
//! [`RegistrationDetails`]. The replies of the product group routes are not modelled.
//!
//! What the OJ text fixes *has* been reconciled against it — registration
//! granularity and identifier linking, commodity codes, the operator-identifier
//! scheme, asynchronous validation. The full account, item by item and split
//! between what is settled and what is still open, is the EU Registry Readiness
//! section of `docs/regulatory/COMPLIANCE.md`. It is not repeated here.
//!
//! That split is the point. This notice used to summarise three open
//! divergences; two were closed and the summary stayed as it was, telling
//! readers not to build against types that had since been fixed. A count is the
//! part that goes stale silently, so the count is gone and the one warning a
//! consumer must not miss is stated directly.
//!
//! The crate is safe to compile for `wasm32-unknown-unknown` — it contains no
//! I/O, no HTTP clients, no async runtime. A host provides the
//! actual HTTP adapter that implements network calls.
//!
//! # Key concepts
//!
//! - **Persistent identifiers** (Annex III; Art. 13 stores them): every DPP registers a
//!   unique product identifier, product item identifier, facility identifier,
//!   and economic operator identifier.
//! - **Registration payload**: the registration data of one passport.
//! - **Submission request**: the published body that registers passports, or
//!   corrects registered ones.
//! - **Asynchronous processing**: a submission opens a task, which is read back
//!   for its status and its result.
//! - **Transfer notification**: when a transfer of responsibility occurs, the
//!   registry must be notified so it can update the responsible operator record.

//! # Module layout
//!
//! - [`identifiers`] — the four Article 13 persistent identifiers (product,
//!   product item, facility, economic operator) and the registration
//!   identifier the registry gives back.
//! - [`granularity`] — [`Granularity`] and [`RegistrationLevel`]: the model /
//!   batch / item level a registration declares and the higher-level
//!   identifiers it must link.
//! - [`payload`] — [`RegistrationPayload`], its [`EuRegistryEnvelope`], and the
//!   published [`SubmissionRequest`].
//! - [`coherence`] — whether a registration agrees with the passport it
//!   registers, as the registry checks on submission (Art. 8(7)(b)–(c)).
//! - [`product_groups`] — the registry's codes for product groups
//!   ([`registry_product_group`]) and sub-groups ([`ProductSubGroup`]).
//! - [`submission`] — [`RegistrationSubmission`]: the passports that travel and
//!   fail together, the caps, operation, task type and outcome of one act of
//!   submitting, and the task read back.
//! - [`response`] — [`EuRegistryResponse`], [`RegistrationDetails`],
//!   [`RegistryStatusCode`].
//! - [`transfer`] — [`TransferNotification`].
//! - [`error`] — [`RegistryValidationError`], [`EuRegistryError`],
//!   [`EuRegistryErrorKind`].
//! - [`basis`] — [`RegistryBasis`]: whether a wire detail is published, was
//!   observed or is ours, in a form a mock and a conformance test can act on.
//! - [`proof`] — [`ProofOfRegistration`]: the Art. 9 artefact evidencing that
//!   the registration obligation was discharged, and the Art. 9(4) ninety-day
//!   window the registry serves it for.
//! - [`endpoint`] — [`RegistryEndpoint`], [`RegistryAuthority`], and the routes
//!   and headers with the basis of each.
//! - [`semantic`] — [`project_battery`](semantic::project_battery): a battery
//!   passport projected into the Commission's battery model, one document per
//!   subgroup and access level, with what the projection leaves out.

pub mod basis;
pub mod coherence;
pub mod endpoint;
pub mod error;
pub mod granularity;
pub mod identifiers;
pub mod payload;
pub mod product_groups;
pub mod proof;
pub mod response;
pub mod semantic;
pub mod submission;
#[cfg(test)]
mod tests;
pub mod transfer;

pub use basis::RegistryBasis;
pub use endpoint::{
    CORRELATION_ID_HEADER, ENDPOINT_BASIS, IDEMPOTENCY_KEY_HEADER, PRODUCT_GROUPS_PATH,
    RECORD_PATH_TEMPLATE, RECORD_VERSION_PATH_TEMPLATE, RECORD_VERSIONS_PATH_TEMPLATE,
    RECORDS_PATH, RegistryAuthority, RegistryEndpoint, SUBMISSION_PATH, TASK_ITEMS_PATH_TEMPLATE,
    TASK_PATH_TEMPLATE, TASKS_PATH, TASKS_SORT_NEWEST_FIRST, TOKEN_PATH, TRANSFER_PATH_TEMPLATE,
};
pub use error::{
    EuRegistryError, EuRegistryErrorKind, RegistryErrorBody, RegistryValidationError,
    STATUS_IDEMPOTENCY_KEY_REUSED, STATUS_IDEMPOTENCY_KEY_REUSED_BASIS,
    SUB_CODE_IDEMPOTENCY_KEY_REUSED,
};
pub use granularity::{Granularity, RegistrationLevel};
pub use identifiers::{
    FacilityIdentifier, OperatorIdentifier, PRODUCT_SCHEME_BASIS, ProductIdentifier,
    ProductItemIdentifier, SCHEME_DID, SCHEME_GTIN, SCHEME_IDENTIFICATION_LINK,
    UniqueRegistrationIdentifier, validate_service_provider,
};
pub use payload::{EuRegistryEnvelope, RegistrationPayload, SubmissionItem, SubmissionRequest};
pub use product_groups::{
    PRODUCT_GROUP_BATTERIES, ProductSubGroup, registry_product_group, registry_product_sub_group,
};
pub use proof::{AVAILABILITY_DAYS, ProofOfRegistration};
pub use response::{EuRegistryResponse, RegistrationDetails, RegistryStatusCode};
pub use submission::{
    AcceptedOperation, ItemOutcome, MAX_CORRELATION_ID_CHARS, MAX_IDEMPOTENCY_KEY_CHARS,
    MAX_ITEM_IDENTIFIER_CHARS, MAX_PASSPORTS_PER_SUBMISSION, MAX_PRODUCT_IDENTIFIER_CHARS,
    MAX_SUBMISSION_BYTES, Page, PassportOutcome, PassportResult, ProcessingInfo,
    REGISTRATION_ERROR_CODES, RegistrationSubmission, RegistryTask, RegistryTaskItem,
    SubmissionItemData, SubmissionOperation, SubmissionOutcome, SubmissionReceipt,
    SubmissionTaskData, TaskMessage, TaskOutcome, TaskType, fits_file_limit,
};
pub use transfer::TransferNotification;

/// Compile-checks this crate's README examples.
///
/// A README example is a public claim about the API, and nothing else in the
/// build compiles one. Without this, a README can advertise a function that
/// does not exist — which is exactly what happened before this harness landed.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
