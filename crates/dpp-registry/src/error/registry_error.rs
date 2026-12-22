//! The errors of the EU Central Registry interface.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::basis::RegistryBasis;

/// Error returned when a bridge identifier fails structural validation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum RegistryValidationError {
    /// A GTIN value is structurally invalid (wrong length or failed mod-10).
    #[error("invalid GTIN '{value}': {reason}")]
    InvalidGtin { value: String, reason: String },
    /// A GLN facility value is structurally invalid (wrong length or failed mod-10).
    #[error("invalid GLN '{value}': {reason}")]
    InvalidGln { value: String, reason: String },
    /// An operator identifier failed the structural/checksum check for its scheme.
    #[error("invalid {scheme} operator identifier '{value}'")]
    InvalidOperatorId { scheme: String, value: String },
    /// A facility identifier in a scheme other than `gln` failed the
    /// structural/checksum check for its scheme, as a malformed LEI or D-U-N-S
    /// number does. A malformed GLN is [`InvalidGln`](Self::InvalidGln).
    #[error("invalid {scheme} facility identifier '{value}'")]
    InvalidFacilityId { scheme: String, value: String },
    /// An operator or facility identifier whose scheme has no EN 18219 clause 6
    /// route this build can establish.
    ///
    /// EN 18219:2026 clause 6.1 has such an identifier follow one of the clause 6
    /// schemes where regulation requires one, and a registration carries both. An
    /// `eori` or a `vat` identifier is well-formed and has no ICD, so it passes
    /// [`validate`](crate::OperatorIdentifier::validate) and is refused here, which
    /// is why this is a separate error and not `InvalidOperatorId`.
    #[error(
        "the {subject} identifier scheme '{scheme}' has no EN 18219 clause 6 route in \
         this build: a registration carries an LEI, a D-U-N-S number or a GLN"
    )]
    NoClause6Route {
        /// What the identifier names: `"operator"` or `"facility"`.
        subject: &'static str,
        /// The scheme string as given.
        scheme: String,
    },
    /// A country code is not a valid ISO 3166-1 alpha-2 code.
    #[error(
        "invalid country code '{code}': must be an ISO 3166-1 alpha-2 code (2 uppercase ASCII letters)"
    )]
    InvalidCountryCode { code: String },
    /// A required payload field is empty.
    #[error("required field '{0}' is empty")]
    MissingRequiredField(String),
    /// An identifier finer than the declared registration level travels with
    /// the payload — e.g. a batch identifier on a model-level registration.
    #[error("a '{granularity}'-level registration must not carry a '{identifier}'")]
    GranularityMismatch {
        granularity: &'static str,
        identifier: &'static str,
    },
    /// The commodity code is not structurally a tariff code (HS-6/CN-8/TARIC-10).
    #[error("invalid commodity code '{value}': expected 6 (HS), 8 (CN) or 10 (TARIC) digits")]
    InvalidCommodityCode { value: String },
    /// A declared back-up URL is not `https://`.
    #[error("back-up URL '{value}' must be https://")]
    InsecureBackupUrl { value: String },
    /// The unique product identifier is longer than the registry accepts.
    ///
    /// The bound is the registry's, not ours — see
    /// [`MAX_PRODUCT_IDENTIFIER_CHARS`](crate::MAX_PRODUCT_IDENTIFIER_CHARS),
    /// including why it is worth re-checking.
    #[error("unique product identifier is {chars} characters; the registry accepts {max}")]
    ProductIdentifierTooLong {
        /// How long the identifier actually is.
        chars: usize,
        /// The most the registry accepts.
        max: usize,
    },
    /// A submission carries no passports, so it would register nothing.
    #[error("a submission must carry at least one passport")]
    EmptySubmission,
    /// A submission carries more passports than the registry accepts.
    #[error("submission carries {count} passports; the registry accepts {max} per submission")]
    SubmissionTooLarge {
        /// How many passports the submission carries.
        count: usize,
        /// The most one submission may carry.
        max: usize,
    },
    /// One passport in a submission failed, so **the submission** failed.
    ///
    /// The index is what makes an all-or-nothing refusal actionable: without it
    /// a caller holding a hundred passports is told only that one of them is
    /// wrong, and the registry assigns no per-passport record to point at —
    /// there are no records, which is the whole reason the refusal is total.
    #[error("passport at index {index} is invalid, so the whole submission is refused: {cause}")]
    SubmissionPassportInvalid {
        /// Zero-based position of the offending passport in the submission.
        index: usize,
        /// Why that passport was refused.
        cause: Box<RegistryValidationError>,
    },
    /// An EN 18219 clause 5 scheme this crate has no registry scheme value for.
    ///
    /// Reachable only because `dpp_domain::identifier::ProductIdentifier` is
    /// `#[non_exhaustive]`: a match on it cannot be exhaustive from here, so a
    /// scheme added upstream and not mapped here arrives as a wildcard. Refusing
    /// is the loudest this crate can be — the alternative is labelling it with
    /// whatever string the wildcard arm happened to choose.
    #[error(
        "'{identifier}' is under an EN 18219 scheme this crate has no registry scheme value for"
    )]
    UnmappedIdentifierScheme {
        /// The identifier, as [`as_str`](dpp_domain::identifier::ProductIdentifier::as_str)
        /// renders it — the only thing knowable about a variant this crate does
        /// not recognise.
        identifier: String,
    },
    /// Two passports in one submission carry the same unique product identifier.
    ///
    /// 👁️ A named refusal in the registry's User Guide (v1.03, chapter 6.2.2):
    /// each passport in a request must be uniquely identifiable. Both positions
    /// are given, because either one may be the mistake.
    #[error("passports at index {first} and {second} carry the same unique product identifier")]
    DuplicateProductIdentifier {
        /// Zero-based position of the first passport carrying the identifier.
        first: usize,
        /// Zero-based position of the passport repeating it.
        second: usize,
    },
    /// The unique product identifier is not a URL the registry accepts.
    #[error("unique product identifier '{value}' {reason}")]
    InvalidProductIdentifierUrl {
        /// The identifier as given.
        value: String,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// Passports of more than one product group in one submission. A
    /// [`SubmissionRequest`](crate::SubmissionRequest) names one.
    #[error(
        "one submission names one product group: passport at index {index} is of '{other}', \
         not '{first}'"
    )]
    MixedProductGroups {
        /// Zero-based position of the first passport of another group.
        index: usize,
        /// The group of the first passport.
        first: String,
        /// The group found at `index`.
        other: String,
    },
    /// A batch or model identifier is longer than the registry accepts, see
    /// [`MAX_ITEM_IDENTIFIER_CHARS`](crate::MAX_ITEM_IDENTIFIER_CHARS).
    #[error("{field} is {chars} characters; the registry accepts {max}")]
    IdentifierTooLong {
        /// The identifier, by its wire name.
        field: &'static str,
        /// How long it is.
        chars: usize,
        /// The most the registry accepts.
        max: usize,
    },
    /// A value does not have the published shape of a unique registration
    /// identifier, see
    /// [`UniqueRegistrationIdentifier`](crate::UniqueRegistrationIdentifier).
    #[error(
        "'{value}' is not a unique registration identifier: expected 30 characters such as \
         URI-JBSW-Y3DP-EHPK-3PXP-7K5A-7"
    )]
    InvalidRegistrationIdentifier {
        /// The value as given.
        value: String,
    },
    /// A proof of registration says the registration happened after the proof
    /// reporting it was generated.
    ///
    /// IR (EU) 2026/1778 Art. 9(2)(d) has the proof carry the registration of the
    /// latest version *at the time it is generated*, so the order is fixed by
    /// the article, and a proof stating the reverse describes events that did not
    /// happen.
    #[error(
        "the proof was generated at {generated_at}, before the registration it reports at {registered_at}"
    )]
    ProofPredatesRegistration {
        /// When the proof says the passport was registered.
        registered_at: DateTime<Utc>,
        /// When the proof says it was generated.
        generated_at: DateTime<Utc>,
    },
    /// The registration contradicts the passport it registers, or leaves out a
    /// link the passport shows exists.
    ///
    /// IR (EU) 2026/1778 Art. 8(7)(b)–(c): the registry reads the passport on
    /// submission and confirms the registration data against it, and against
    /// the level it is registered at.
    #[error("{}", incoherent_message(.field, .registered.as_deref(), .in_passport))]
    Incoherent {
        /// The registration field, by its wire name.
        field: &'static str,
        /// What the registration says, or `None` where it says nothing.
        registered: Option<String>,
        /// What the passport states.
        in_passport: String,
    },
    /// The passport's known product group could not be read as typed data, so
    /// its registration coherence cannot be evaluated.
    #[error("registry coherence was not evaluated: {reason}")]
    NotEvaluated {
        /// Why the stored payload was not available to the typed check.
        reason: String,
    },
}

/// The text of [`RegistryValidationError::Incoherent`], which reads differently
/// where the registration states a value and where it leaves the field out.
fn incoherent_message(field: &str, registered: Option<&str>, in_passport: &str) -> String {
    match registered {
        Some(registered) => format!(
            "the registration's {field} is '{registered}', and the passport states '{in_passport}'"
        ),
        None => format!(
            "the registration leaves out {field}, which the passport states as '{in_passport}'"
        ),
    }
}

/// Error categories for EU registry operations.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum EuRegistryErrorKind {
    /// Network or transport failure.
    ConnectionFailed,
    /// Authentication or authorisation failure.
    Unauthorized,
    /// The registry returned an unexpected response format.
    InvalidResponse,
    /// The registration was rejected by the registry.
    RegistrationRejected,
    /// Rate limit exceeded.
    RateLimited,
    /// The passport was not found in the registry.
    NotFound,
    /// The registry reported an internal error.
    RegistryInternalError,
    /// Request timed out.
    Timeout,
}

impl EuRegistryErrorKind {
    /// The HTTP status this kind is reported as, and what backs the choice.
    ///
    /// `None` for the kinds that describe something other than a response: a
    /// connection that never completed and a timeout have no status because no
    /// status arrived, and [`InvalidResponse`](Self::InvalidResponse) is *this
    /// crate's* verdict on a response whose own status could be anything. A
    /// caller inventing a number for those would be putting a value on the wire
    /// that no registry chose.
    ///
    /// 📄 Each status is the one the Commission's published OpenAPI documents
    /// give for that failure. A registration the registry refuses *after*
    /// accepting the request is not among them: the request answers 202 and the
    /// refusal is the task's business result, so 422 here is a request refused
    /// on arrival. The documents also give 400, 403, 409 and 413, which have no
    /// kind of their own.
    ///
    /// Matched exhaustively on purpose. The enum is `#[non_exhaustive]` to
    /// downstream, but inside this crate a new kind must be given a status here
    /// or this stops compiling — a wildcard arm would hand it one silently.
    #[must_use]
    pub fn http_status(&self) -> Option<(u16, RegistryBasis)> {
        let status = match self {
            Self::Unauthorized => 401,
            Self::RegistrationRejected => 422,
            Self::RateLimited => 429,
            Self::NotFound => 404,
            Self::RegistryInternalError => 500,
            Self::ConnectionFailed | Self::Timeout | Self::InvalidResponse => return None,
        };
        let basis = RegistryBasis::Published {
            on: crate::endpoint::PUBLISHED_ON,
        };
        Some((status, basis))
    }
}

/// Error returned by EU registry operations.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("EU Registry error ({kind:?}): {message}")]
pub struct EuRegistryError {
    pub kind: EuRegistryErrorKind,
    pub message: String,
    /// HTTP status code, if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_code: Option<u16>,
    /// Registry-specific error code, if available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registry_error_code: Option<String>,
}

/// An error body returned by the registry.
///
/// 📄 **Published** as `ApiErrorMessage`: `message`, `code`, `subCode`,
/// `status`, `correlationId` and `timestamp`. 👁️ `traceId` is not in it; the
/// registry's web client reads one and quotes it to the helpdesk.
///
/// Every field is optional here, including `message`, which the specification
/// requires. This is read off a call that failed, and a body missing one field
/// should still yield the others.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryErrorBody {
    /// The high-level error code, as `CONFLICT`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// A more precise, domain-specific code beneath it.
    ///
    /// A `String` rather than an enum: the specification gives examples and no
    /// list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_code: Option<String>,
    /// The HTTP status, repeated in the body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    /// The correlation identifier to quote in a support request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<String>,
    /// When the error was generated, as the registry wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    /// The registry's own trace identifier, quotable to the helpdesk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
    /// Anything human-readable the registry supplied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// The HTTP status accompanying [`SUB_CODE_IDEMPOTENCY_KEY_REUSED`].
///
/// 📄 **Published** as the `Conflict` response. Stated as a constant rather than
/// left inside [`EuRegistryErrorKind::http_status`] because it does not belong
/// to any [`EuRegistryErrorKind`]: there is no `Conflict` kind for it to hang
/// on.
pub const STATUS_IDEMPOTENCY_KEY_REUSED: u16 = 409;

/// What backs [`STATUS_IDEMPOTENCY_KEY_REUSED`].
pub const STATUS_IDEMPOTENCY_KEY_REUSED_BASIS: RegistryBasis = RegistryBasis::Published {
    on: crate::endpoint::PUBLISHED_ON,
};

/// The code accompanying **409** when an idempotency key is reused with a
/// different request body.
///
/// 📄 **Published.** Nothing was created: the key already names another body. A
/// caller sends the new body under a new key, or sends the first body again,
/// which answers 202 with the task accepted then.
pub const SUB_CODE_IDEMPOTENCY_KEY_REUSED: &str = "CONFLICT_IDEMPOTENCY_KEY_ALREADY_USED";

impl RegistryErrorBody {
    /// Whether this body reports a reused idempotency key.
    ///
    /// The published response calls the value an error code without naming the
    /// field, so both `subCode`, where the registry's web client reads it, and
    /// `code` are looked at.
    #[must_use]
    pub fn is_idempotency_key_reused(&self) -> bool {
        [&self.sub_code, &self.code]
            .into_iter()
            .any(|code| code.as_deref() == Some(SUB_CODE_IDEMPOTENCY_KEY_REUSED))
    }
}
