//! Registry endpoint paths, headers and the basis each rests on.

use serde::{Deserialize, Serialize};

use crate::basis::RegistryBasis;

/// The date the Commission published the OpenAPI documents the routes are read
/// from: *DPP Registry Service API* 2.0.0 and *DPP Activity Dashboard Service
/// API* 2.0.0. The documents' own changelog dates the version a day earlier.
///
/// One constant rather than a literal per entry, so that reading a later
/// publication moves every value it restates together. The guide that gives
/// [`TOKEN_PATH`] has the same date.
pub(crate) const PUBLISHED_ON: &str = "2026-12-18";

/// DPP submission, relative to [`RegistryEndpoint::base_url`]: `POST` registers
/// passports that are new to the registry, `PUT` corrects the registration data
/// of passports the caller's organisation has already registered.
///
/// 📄 **Published** in the *DPP Registry Service API*. Both methods take the
/// same JSON body (`productGroup`, `productSubGroup` and between 1 and 100
/// items) and require [`IDEMPOTENCY_KEY_HEADER`]. Both answer **202** with the
/// identifier of the task that processes the submission, which says the request
/// was accepted for processing and nothing about any passport in it.
///
/// The body is [`SubmissionRequest`](crate::SubmissionRequest), and
/// [`SubmissionOperation`](crate::SubmissionOperation) names the method.
///
/// ⚠️ [`EuRegistryEnvelope`](crate::EuRegistryEnvelope) is **not** that body. It
/// carries the registration data as this crate models it.
pub const SUBMISSION_PATH: &str = "/dpp/submission";

/// The registry's product groups and their sub-groups, relative to
/// [`RegistryEndpoint::base_url`].
///
/// 📄 **Published** as `listProductGroups`. Each group carries a `code`, which
/// is what a submission names (see
/// [`registry_product_group`](crate::registry_product_group)), a `label` and its
/// `productSubGroups`, each with a `code` and a `label`.
pub const PRODUCT_GROUPS_PATH: &str = "/dpp/product-groups";

/// The registrations of the caller's organisation, relative to
/// [`RegistryEndpoint::base_url`].
///
/// 📄 **Published** as `listDppRegistrationRecords`. Filtered by
/// `uniqueProductIdentifier`, `uniqueRegistrationIdentifier` (both matched
/// exactly), `productGroup`, `productSubGroup`, `registrationDateFrom` and
/// `registrationDateTo`, paged by `page` (from `0`) and `size` (25 by default,
/// at most 100), and sorted by `registrationDate`, newest first by default.
/// `Accept: text/csv` returns the same page as CSV.
pub const RECORDS_PATH: &str = "/dpp/records";

/// The latest version of one registration, relative to
/// [`RegistryEndpoint::base_url`].
///
/// `{id}` is the **registration identifier** the registry generated
/// ([`UniqueRegistrationIdentifier`](crate::UniqueRegistrationIdentifier)), and
/// never a caller's own passport identifier, which the registry has no record
/// of.
///
/// 📄 **Published** as `getLatestDppRegistrationDetails`. The record carries the
/// registration's `status`, so this is also how a status is read. It answers
/// only the organisation that owns the registration.
pub const RECORD_PATH_TEMPLATE: &str = "/dpp/records/{id}";

/// The versions of one registration, newest first, relative to
/// [`RegistryEndpoint::base_url`].
///
/// 📄 **Published** as `listDppRegistrationVersions`. `{id}` as for
/// [`RECORD_PATH_TEMPLATE`].
pub const RECORD_VERSIONS_PATH_TEMPLATE: &str = "/dpp/records/{id}/versions";

/// One version of one registration, relative to
/// [`RegistryEndpoint::base_url`].
///
/// 📄 **Published** as `getDppRegistrationVersionDetails`. `{id}` as for
/// [`RECORD_PATH_TEMPLATE`]; `{version}` is the version number, from `1`.
pub const RECORD_VERSION_PATH_TEMPLATE: &str = "/dpp/records/{id}/versions/{version}";

/// The tasks of the caller's organisation, relative to
/// [`RegistryEndpoint::dashboard_base_url`].
///
/// 📄 **Published** as `listTasks` in the *DPP Activity Dashboard Service API*.
/// Filtered by `status`, `taskType` (see [`TaskType`](crate::TaskType)),
/// `submittedFrom` and `submittedTo`, and paged by `page` (from `0`) and `size`
/// (25 by default, at most 100). A row carries its terminal outcome only when
/// `extended=true` is sent.
///
/// `sort` is `<field>,<direction>`, the direction `asc` or `desc`, over
/// `submittedAt`, `status`, `completedAt`, `type`, `displayName` or
/// `outcomeResult`. It defaults to [`TASKS_SORT_NEWEST_FIRST`].
pub const TASKS_PATH: &str = "/tasks";

/// The task list's default `sort`: newest submission first.
///
/// 📄 **Published** as the default of [`TASKS_PATH`].
pub const TASKS_SORT_NEWEST_FIRST: &str = "submittedAt,desc";

/// One task, relative to [`RegistryEndpoint::dashboard_base_url`].
///
/// `{id}` is the **task identifier** (`taskId`), not the correlation identifier.
///
/// 📄 **Published** as `getTask`. The task's `status` says where processing has
/// got to and its `outcome.outcomeResult` what the business result was; see
/// [`SubmissionOutcome`](crate::SubmissionOutcome), which reads both.
pub const TASK_PATH_TEMPLATE: &str = "/tasks/{id}";

/// What happened to each item of one task, relative to
/// [`RegistryEndpoint::dashboard_base_url`].
///
/// 📄 **Published** as `listTaskItems`, paged as [`TASKS_PATH`] is.
/// `Accept: text/csv` returns the same page as CSV. `{id}` as for
/// [`TASK_PATH_TEMPLATE`].
pub const TASK_ITEMS_PATH_TEMPLATE: &str = "/tasks/{id}/items";

/// Transfer notification, relative to [`RegistryEndpoint::base_url`].
///
/// `{id}` is the registration identifier: a transfer moves a registered passport
/// (Art. 6a), so it names the record.
///
/// ⚠️ **Invented.** IR (EU) 2026/1778 Art. 6a establishes that transfers happen,
/// and neither it nor the published OpenAPI documents give a route. Whether a
/// transfer route would honour an idempotency key is therefore unknown too.
pub const TRANSFER_PATH_TEMPLATE: &str = "/registrations/{id}/transfer";

/// Where an authentication token is obtained, relative to the authentication
/// service's **host**, not to [`RegistryEndpoint::base_url`], which carries the
/// `/api/v1` prefix the API sits under.
///
/// 📄 **Published** in the *DPP Registry Service Account Technical Integration
/// Guide* v1.1, chapter 5.1, for both environments. The OpenAPI documents
/// require a bearer JWT on every call and leave how one is obtained to that
/// guide; see [`RegistryEndpoint::token_endpoint`].
pub const TOKEN_PATH: &str = "/oauth2/token";

/// The HTTP header carrying a write's idempotency key.
///
/// 📄 **Published**: required on `POST` and `PUT` of [`SUBMISSION_PATH`], at
/// most [`MAX_IDEMPOTENCY_KEY_CHARS`](crate::MAX_IDEMPOTENCY_KEY_CHARS)
/// characters, and scoped to the caller's organisation and the operation, so a
/// registration and a correction do not share keys.
///
/// - The same key with the same request body answers **202** with the task
///   accepted the first time and creates no new work. Item order, and optional
///   fields that are omitted, `null` or blank, do not change the comparison.
/// - The same key with a different body answers **409** with
///   [`SUB_CODE_IDEMPOTENCY_KEY_REUSED`](crate::SUB_CODE_IDEMPOTENCY_KEY_REUSED)
///   and creates nothing.
///
/// This is a **header**: a value carried in the body de-duplicates nothing. See
/// [`EuRegistryEnvelope::request_id`](crate::EuRegistryEnvelope::request_id),
/// which is ours and is a different thing.
pub const IDEMPOTENCY_KEY_HEADER: &str = "Idempotency-Key";

/// The HTTP header carrying the correlation identifier.
///
/// 📄 **Published**: optional on a submission, at most
/// [`MAX_CORRELATION_ID_CHARS`](crate::MAX_CORRELATION_ID_CHARS) characters.
/// The registry generates one where none is sent, and returns the one in effect
/// on the 202 reply. It is for tracing and support: a task is fetched by its
/// `taskId`, and no route takes a correlation identifier.
pub const CORRELATION_ID_HEADER: &str = "X-Correlation-Id";

/// Short for the basis of a value the published documents state.
const PUBLISHED: RegistryBasis = RegistryBasis::Published { on: PUBLISHED_ON };

/// Every wire constant this module declares, with what backs it.
///
/// The same split the constants state in prose, in a form code can act on: a
/// mock can report the basis of each route it serves, and a test can assert it
/// exercised nothing [`RegistryBasis::Assumed`]. See [`crate::basis`] for why
/// that matters.
///
/// 🚨 **This table is the contract, and a test holds it to the constants.** A
/// path added to this module and not to the table would be a route with no
/// stated provenance, which is the state the module was in before the table
/// existed, so `every_wire_constant_declares_a_basis` fails until both agree.
///
/// A slice rather than an array, so that declaring a route does not change the
/// constant's type for every caller that names it.
pub const ENDPOINT_BASIS: &[(&str, RegistryBasis)] = &[
    (SUBMISSION_PATH, PUBLISHED),
    (PRODUCT_GROUPS_PATH, PUBLISHED),
    (RECORDS_PATH, PUBLISHED),
    (RECORD_PATH_TEMPLATE, PUBLISHED),
    (RECORD_VERSIONS_PATH_TEMPLATE, PUBLISHED),
    (RECORD_VERSION_PATH_TEMPLATE, PUBLISHED),
    (TASKS_PATH, PUBLISHED),
    (TASKS_SORT_NEWEST_FIRST, PUBLISHED),
    (TASK_PATH_TEMPLATE, PUBLISHED),
    (TASK_ITEMS_PATH_TEMPLATE, PUBLISHED),
    (TRANSFER_PATH_TEMPLATE, RegistryBasis::Assumed),
    (TOKEN_PATH, PUBLISHED),
    (IDEMPOTENCY_KEY_HEADER, PUBLISHED),
    (CORRELATION_ID_HEADER, PUBLISHED),
];

/// What backs `value`, or `None` if this module does not declare it.
///
/// `None` is not "invented" — it is "this crate never said this". A caller
/// getting `None` for a route it believes it took from here has a typo or a
/// stale copy, and answering `Assumed` would hide that behind a plausible one.
#[must_use]
pub fn basis_of(value: &str) -> Option<RegistryBasis> {
    ENDPOINT_BASIS
        .iter()
        .find(|(declared, _)| *declared == value)
        .map(|(_, basis)| *basis)
}

/// Who answers at an endpoint.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RegistryAuthority {
    /// EU Central DPP Registry (production).
    EuCentral,
    /// EU Sandbox / test environment.
    EuSandbox,
    /// National registry (member state specific).
    National(String),
    /// A stand-in a consumer runs itself, to exercise its own registration path
    /// end to end without the Commission's registry.
    ///
    /// 🚨 **Not an authority.** Nothing registered with a stand-in is
    /// registered, and a consumer must refuse to run against one wherever a
    /// registration would carry legal weight. It exists as a named variant so
    /// that a stand-in is never described as something it is not — the
    /// alternative is labelling it `National(..)` or `EuSandbox`, which states a
    /// relationship with a public authority that does not exist.
    StandIn,
}

/// Configuration for connecting to a specific EU registry endpoint.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RegistryEndpoint {
    /// Which authority this endpoint belongs to.
    pub authority: RegistryAuthority,
    /// Base URL of the registry API: submission, product groups, registration
    /// records, and the placeholder transfer route.
    pub base_url: String,
    /// Base URL of the dashboard service, where a submission's outcome is read
    /// back as a task: [`TASKS_PATH`], [`TASK_PATH_TEMPLATE`] and
    /// [`TASK_ITEMS_PATH_TEMPLATE`].
    ///
    /// 📄 A separate service in the published documents, under `/dashboard` on
    /// the registry API's host.
    pub dashboard_base_url: String,
    /// The version of the API this endpoint speaks. The published registry and
    /// dashboard documents are both `2.0.0`; the path prefix is `/api/v1`.
    pub api_version: String,
    /// Where an authentication token for the API is obtained, if applicable.
    ///
    /// 📄 A service account of a verified organisation asks for one here with the
    /// OAuth 2.0 client credentials grant and `private_key_jwt`: a short-lived JWT
    /// that it signs with its own P-384 or P-521 key. The registry takes no shared
    /// client secret. Signing that JWT and asking for the token are the caller's
    /// part.
    ///
    /// ⚠️ **The token is the session, not the identity.** IR (EU) 2026/1778
    /// **Art. 2(3)** defines an *authentication token* as one used to prove
    /// authenticated sessions or delegated access between applications and the
    /// registry, and **Art. 18(1)(b)** stores such tokens as user credentials,
    /// so a token in front of the API is consistent with the act. Identity is a
    /// separate thing: the verified status of **Art. 4**, proved by qualified
    /// electronic seal or attestation and lapsing after at most three years. A
    /// token proves neither.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_endpoint: Option<String>,
}

impl RegistryEndpoint {
    /// Create a sandbox endpoint for development/testing.
    pub fn sandbox() -> Self {
        Self {
            authority: RegistryAuthority::EuSandbox,
            // 📄 The acceptance server of the published registry document. The
            // published `registry.acc.…` address serves the web interface.
            base_url: "https://reg.acc.product-passport.ec.europa.eu/api/v1".into(),
            // 📄 The acceptance server of the published dashboard document.
            dashboard_base_url: "https://reg.acc.product-passport.ec.europa.eu/dashboard/api/v1"
                .into(),
            api_version: "2.0.0".into(),
            // 📄 The acceptance token endpoint, see `TOKEN_PATH`.
            token_endpoint: Some(format!(
                "https://auth.acc.product-passport.ec.europa.eu{TOKEN_PATH}"
            )),
        }
    }

    /// Create a production endpoint.
    ///
    /// 📄 The hosts are the production servers of the published documents. A
    /// token is not identity: a verified operator proves identity by qualified
    /// electronic seal or qualified electronic attestation of attributes (IR (EU)
    /// 2026/1778 Arts. 4–5).
    ///
    /// Do NOT point this at real products yet: no type here has been exercised
    /// against the service.
    pub fn production() -> Self {
        Self {
            authority: RegistryAuthority::EuCentral,
            // 📄 As for the sandbox: the published `registry.…` address serves
            // the interface, and the API is on `reg.…`.
            base_url: "https://reg.product-passport.ec.europa.eu/api/v1".into(),
            dashboard_base_url: "https://reg.product-passport.ec.europa.eu/dashboard/api/v1".into(),
            api_version: "2.0.0".into(),
            // 📄 The production token endpoint, as for the sandbox.
            token_endpoint: Some(format!(
                "https://auth.product-passport.ec.europa.eu{TOKEN_PATH}"
            )),
        }
    }

    /// An endpoint for a [`StandIn`](RegistryAuthority::StandIn) served at
    /// `origin` (scheme, host and port; a trailing slash is dropped).
    ///
    /// Shaped like the Commission's two endpoints — the API under `/api/v1`, the
    /// dashboard under `/dashboard/api/v1`, a token URL beside them, all on one
    /// origin here — so that a caller exercises the same path against a
    /// stand-in as it would against the registry. That sameness is the point
    /// and also the limit: a stand-in built from this crate's paths agrees with
    /// this crate, and says nothing about the registry. Check the
    /// [`RegistryBasis`] of each route it serves before reading a green run as
    /// more than that.
    #[must_use]
    pub fn stand_in(origin: &str) -> Self {
        let origin = origin.trim_end_matches('/');
        Self {
            authority: RegistryAuthority::StandIn,
            base_url: format!("{origin}/api/v1"),
            dashboard_base_url: format!("{origin}/dashboard/api/v1"),
            api_version: "2.0.0".into(),
            token_endpoint: Some(format!("{origin}{TOKEN_PATH}")),
        }
    }
}
