//! The basis each wire constant and status declares.

use super::super::*;

/// The submission limits, recorded so a batch implementation inherits them
/// rather than rediscovering them at the registry.
#[test]
fn the_submission_limits_are_recorded() {
    assert_eq!(MAX_PASSPORTS_PER_SUBMISSION, 100);
    assert_eq!(MAX_SUBMISSION_BYTES, 1_073_741_824);
    assert_eq!(MAX_IDEMPOTENCY_KEY_CHARS, 128);
    assert_eq!(MAX_CORRELATION_ID_CHARS, 128);
}

// ── Evidence tier ────────────────────────────────────────────────────────────

/// 🚨 Every wire constant this crate declares must state what backs it.
///
/// The table is only a contract if nothing can be added beside it. A path
/// declared in `endpoint` and left out of `ENDPOINT_BASIS` is a route with no
/// provenance — which is what every route was before the table existed, and the
/// state a reader cannot distinguish from "we checked and it is fine".
///
/// Listed here by name rather than derived, deliberately: deriving the list from
/// the table would make the table agree with itself.
#[test]
fn every_wire_constant_declares_a_basis() {
    for declared in PUBLISHED_CONSTANTS.iter().chain(ASSUMED_CONSTANTS) {
        assert!(
            endpoint::basis_of(declared).is_some(),
            "{declared} is declared by this crate and states no basis — add it to ENDPOINT_BASIS"
        );
    }

    // And nothing in the table that the crate does not declare, so a renamed
    // constant cannot leave a stale entry behind vouching for a dead route.
    assert_eq!(
        ENDPOINT_BASIS.len(),
        PUBLISHED_CONSTANTS.len() + ASSUMED_CONSTANTS.len(),
        "the table grew or shrank without this test being told"
    );
}

/// The wire constants the published documents state.
const PUBLISHED_CONSTANTS: &[&str] = &[
    SUBMISSION_PATH,
    PRODUCT_GROUPS_PATH,
    RECORDS_PATH,
    RECORD_PATH_TEMPLATE,
    RECORD_VERSIONS_PATH_TEMPLATE,
    RECORD_VERSION_PATH_TEMPLATE,
    TASKS_PATH,
    TASKS_SORT_NEWEST_FIRST,
    TASK_PATH_TEMPLATE,
    TASK_ITEMS_PATH_TEMPLATE,
    IDEMPOTENCY_KEY_HEADER,
    CORRELATION_ID_HEADER,
];

/// The wire constants nothing backs. A transfer needs *a* route and a token has
/// to come from somewhere, and naming one is not knowing it.
const ASSUMED_CONSTANTS: &[&str] = &[TRANSFER_PATH_TEMPLATE, TOKEN_PATH];

/// What is published is published, and what is not says so.
///
/// Pinned per constant rather than counted. A count would still pass if an
/// invented route were quietly relabelled as published, which is the single
/// change this whole tier exists to make impossible to do silently.
#[test]
fn each_route_carries_the_tier_its_prose_claims() {
    for published in PUBLISHED_CONSTANTS {
        let basis = endpoint::basis_of(published).expect("declared");
        assert!(basis.is_published(), "{published} is published");
        assert!(basis.is_backed(), "{published} is backed");
        assert!(!basis.is_observed(), "{published} is not an observation");
        assert_eq!(
            basis.published_on(),
            Some("2026-12-18"),
            "a publication must carry its date"
        );
    }

    for assumed in ASSUMED_CONSTANTS {
        let basis = endpoint::basis_of(assumed).expect("declared");
        assert!(!basis.is_backed(), "{assumed} rests on nothing");
        assert_eq!(basis.published_on(), None);
        assert_eq!(basis.observed_on(), None);
    }
}

/// An observation is backed without being published, and a consumer reading the
/// serialised basis can tell the two apart.
#[test]
fn an_observed_value_is_backed_but_not_published() {
    let observed = RegistryBasis::Observed { on: "2026-10-20" };
    assert!(observed.is_backed());
    assert!(observed.is_observed());
    assert!(!observed.is_published());
    assert_eq!(observed.observed_on(), Some("2026-10-20"));
    assert_eq!(observed.published_on(), None);

    assert_eq!(
        serde_json::to_value(observed).unwrap(),
        serde_json::json!({ "basis": "observed", "on": "2026-10-20" })
    );
    assert_eq!(
        serde_json::to_value(RegistryBasis::Published { on: "2026-12-18" }).unwrap(),
        serde_json::json!({ "basis": "published", "on": "2026-12-18" })
    );
}

/// A value this crate never declared answers `None`, not `Assumed`.
///
/// The difference matters to the caller: `Assumed` says "ours, and unbacked",
/// which is a statement about a route we named. `None` says "we never said
/// this", which for a caller that believes it copied the route from here means
/// a typo or a stale pin — and answering `Assumed` would dress that up as an
/// expected outcome.
#[test]
fn an_undeclared_route_has_no_basis_rather_than_a_default_one() {
    assert_eq!(endpoint::basis_of("/registrations"), None);
    assert_eq!(endpoint::basis_of(""), None);
}

/// The dashboard sorts by `<field>,<direction>`, and the default is newest first.
/// A caller builds its query from this value and reads only the front of a long
/// list on the strength of it, so what it names is pinned: the field a task
/// carries its submission time under, and the descending direction.
#[test]
fn the_newest_first_sort_is_a_field_and_a_direction() {
    let (field, direction) = endpoint::TASKS_SORT_NEWEST_FIRST
        .split_once(',')
        .expect("a sort is a field, a comma and a direction");
    assert_eq!(field, "submittedAt");
    assert_eq!(direction, "desc");
}

/// Every error kind decides its status here, or says it has none, and each
/// status is one the published documents give.
///
/// The exhaustive `match` inside `http_status` is what makes a new kind a
/// compile error rather than a silent default; this is the other half.
#[test]
fn every_status_is_the_published_one() {
    use EuRegistryErrorKind as Kind;

    let with_status = [
        (Kind::Unauthorized, 401),
        (Kind::RegistrationRejected, 422),
        (Kind::RateLimited, 429),
        (Kind::NotFound, 404),
        (Kind::RegistryInternalError, 500),
    ];
    for (kind, expected) in &with_status {
        let (status, basis) = kind.http_status().expect("this kind is a response");
        assert_eq!(status, *expected, "{kind:?}");
        assert!(basis.is_published(), "{kind:?}");
    }

    // No response, so no status to report. Inventing one would put a number on
    // the wire that no registry chose.
    for kind in &[Kind::ConnectionFailed, Kind::Timeout, Kind::InvalidResponse] {
        assert_eq!(kind.http_status(), None, "{kind:?} describes no response");
    }
}

/// The one status that belongs to no error kind.
#[test]
fn the_reused_key_status_is_published() {
    assert_eq!(STATUS_IDEMPOTENCY_KEY_REUSED, 409);
    assert!(STATUS_IDEMPOTENCY_KEY_REUSED_BASIS.is_published());
}

// ── Annex III(l): the service provider reference ─────────────────────────────
