//! The submission routes, idempotency and identifier limits the registry applies.

use super::super::*;
use super::common::*;
use chrono::Utc;
use uuid::Uuid;

/// The routes as the published documents write them, below `/api/v1`. The web
/// client's routes, which these replace, are not the documented ones.
#[test]
fn the_routes_are_the_published_ones() {
    assert_eq!(SUBMISSION_PATH, "/dpp/submission");
    assert_eq!(PRODUCT_GROUPS_PATH, "/dpp/product-groups");
    assert_eq!(RECORDS_PATH, "/dpp/records");
    assert_eq!(RECORD_PATH_TEMPLATE, "/dpp/records/{id}");
    assert_eq!(RECORD_VERSIONS_PATH_TEMPLATE, "/dpp/records/{id}/versions");
    assert_eq!(
        RECORD_VERSION_PATH_TEMPLATE,
        "/dpp/records/{id}/versions/{version}"
    );
    assert_eq!(TASKS_PATH, "/tasks");
    assert_eq!(TASK_PATH_TEMPLATE, "/tasks/{id}");
    assert_eq!(TASK_ITEMS_PATH_TEMPLATE, "/tasks/{id}/items");
}

/// Idempotency is a header, not an envelope field. Both halves matter: the
/// header must be spelled as the registry spells it, and `request_id` must not
/// be mistaken for it again.
#[test]
fn idempotency_is_a_header_and_request_id_is_not_it() {
    assert_eq!(IDEMPOTENCY_KEY_HEADER, "Idempotency-Key");
    assert_eq!(CORRELATION_ID_HEADER, "X-Correlation-Id");

    let envelope = EuRegistryEnvelope {
        api_version: "1.0".into(),
        request_id: Uuid::now_v7(),
        timestamp: Utc::now(),
        submission: RegistrationSubmission::single(sample_payload()),
    };
    let json = serde_json::to_value(&envelope).unwrap();
    // It travels as ordinary payload under our own name, and de-duplicates
    // nothing at the registry.
    assert!(json.get("requestId").is_some());
    assert!(json.get("idempotencyKey").is_none());
}

/// The 409 for a key reused with another body. Nothing was created, so a caller
/// has to recognise it, under whichever of the two code fields carries it.
#[test]
fn a_reused_idempotency_key_is_recognisable() {
    let body: RegistryErrorBody = serde_json::from_value(serde_json::json!({
        "subCode": "CONFLICT_IDEMPOTENCY_KEY_ALREADY_USED",
        "traceId": "abc123",
    }))
    .unwrap();
    assert!(body.is_idempotency_key_reused());
    assert_eq!(body.trace_id.as_deref(), Some("abc123"));

    let coded: RegistryErrorBody = serde_json::from_value(serde_json::json!({
        "code": "CONFLICT_IDEMPOTENCY_KEY_ALREADY_USED",
    }))
    .unwrap();
    assert!(coded.is_idempotency_key_reused());

    let other: RegistryErrorBody = serde_json::from_value(serde_json::json!({
        "code": "CONFLICT",
        "subCode": "SOMETHING_ELSE",
    }))
    .unwrap();
    assert!(!other.is_idempotency_key_reused());

    // An error body carrying none of the fields is still readable, so absence
    // must not be a parse failure.
    let bare: RegistryErrorBody = serde_json::from_value(serde_json::json!({})).unwrap();
    assert!(!bare.is_idempotency_key_reused());
    assert!(bare.trace_id.is_none());
}

/// Every field of the published error body is read.
#[test]
fn the_published_error_body_is_read_whole() {
    let body: RegistryErrorBody = serde_json::from_value(serde_json::json!({
        "message": "The request conflicts with an earlier one.",
        "code": "CONFLICT",
        "subCode": "CONFLICT_ASYNC_OPERATION_IN_PROGRESS",
        "status": 409,
        "correlationId": "corr-1",
        "timestamp": "2027-01-02T03:04:05Z",
    }))
    .unwrap();

    assert_eq!(
        body.message.as_deref(),
        Some("The request conflicts with an earlier one.")
    );
    assert_eq!(body.code.as_deref(), Some("CONFLICT"));
    assert_eq!(
        body.sub_code.as_deref(),
        Some("CONFLICT_ASYNC_OPERATION_IN_PROGRESS")
    );
    assert_eq!(body.status, Some(409));
    assert_eq!(body.correlation_id.as_deref(), Some("corr-1"));
    assert_eq!(body.timestamp.as_deref(), Some("2027-01-02T03:04:05Z"));
}

/// The number that reversed a design risk. A Digital Link of the shape this
/// workspace builds must fit with room to spare — that is the whole point of
/// the constant, and a regression to 50 would fail here rather than at the
/// registry.
#[test]
fn a_digital_link_carrier_url_fits_the_identifier_limit() {
    assert_eq!(MAX_PRODUCT_IDENTIFIER_CHARS, 2000);

    let payload = sample_payload();
    // The real shape: host + GTIN-14 + a 20-character serial. The exact count
    // moves with the host, so what is asserted is the order of magnitude and
    // the headroom — not a figure that a longer hostname would falsify.
    let carrier = "https://id.example.com/01/09506000134352/21/ABCDEFGHIJKLMNOPQRST";
    assert_eq!(carrier.chars().count(), 64);
    assert!(carrier.chars().count() * 30 < MAX_PRODUCT_IDENTIFIER_CHARS);

    let mut fits = payload.clone();
    fits.digital_link_url = carrier.into();
    assert!(fits.validate().is_ok());
}

#[test]
fn an_over_long_product_identifier_is_refused() {
    let mut payload = sample_payload();
    payload.digital_link_url = format!(
        "https://id.example.com/01/{}",
        "0".repeat(MAX_PRODUCT_IDENTIFIER_CHARS)
    );
    let chars = payload.digital_link_url.chars().count();

    // The longest one it takes, first.
    let mut longest = payload.clone();
    longest
        .digital_link_url
        .truncate(MAX_PRODUCT_IDENTIFIER_CHARS);
    assert!(longest.validate().is_ok());

    assert_eq!(
        payload.validate(),
        Err(RegistryValidationError::ProductIdentifierTooLong {
            chars,
            max: MAX_PRODUCT_IDENTIFIER_CHARS,
        })
    );
}

/// Counted in characters, not bytes. An internationalised host is not longer
/// than the registry thinks it is.
#[test]
fn the_identifier_limit_counts_characters_not_bytes() {
    let mut payload = sample_payload();
    // 1999 characters, of which many are multi-byte — over the limit in bytes,
    // under it in chars.
    payload.digital_link_url = format!("https://é.example/{}", "é".repeat(1981));
    assert_eq!(payload.digital_link_url.chars().count(), 1999);
    assert!(payload.digital_link_url.len() > MAX_PRODUCT_IDENTIFIER_CHARS);
    assert!(payload.validate().is_ok());
}

/// 👁️ The registry takes the identifier only as an `https://` URL, and refuses
/// one naming a non-permitted port (User Guide v1.03 chapter 6.2). Which ports
/// are permitted is unstated, so only the default one is let through.
#[test]
fn the_identifier_must_be_an_https_url_on_the_default_port() {
    let with_url = |url: &str| RegistrationPayload {
        digital_link_url: url.into(),
        ..sample_payload()
    };
    let refused = |url: &str| match with_url(url).validate() {
        Err(RegistryValidationError::InvalidProductIdentifierUrl { value, reason }) => {
            assert_eq!(value, url);
            reason
        }
        other => panic!("{url} should be refused as a URL, got {other:?}"),
    };

    assert_eq!(
        refused("http://id.example.com/01/09506000134352"),
        "must start with https://"
    );
    assert_eq!(
        refused("did:web:id.example.com:p:1"),
        "must start with https://"
    );
    assert_eq!(refused("https:///01/09506000134352"), "names no host");
    assert_eq!(
        refused("https://id.example.com:8443/01/09506000134352"),
        "names a port other than 443"
    );
    assert_eq!(
        refused("https://[2001:db8::1]:8443/01/09506000134352"),
        "names a port other than 443"
    );

    for url in [
        "https://id.example.com/01/0950 6000134352",
        "https://id.example.com/01/09506000134352\n",
        "https://id.example.com\\@other.example/01/09506000134352",
    ] {
        assert_eq!(
            refused(url),
            "contains a space, a control character or a backslash"
        );
    }

    for accepted in [
        "https://id.example.com/01/09506000134352",
        "https://id.example.com:443/01/09506000134352",
        "https://[2001:db8::1]/01/09506000134352",
        "https://[2001:db8::]/01/09506000134352",
        "https://id.example.com?x=1",
    ] {
        assert!(
            with_url(accepted).validate().is_ok(),
            "{accepted} should be accepted: {:?}",
            with_url(accepted).validate()
        );
    }
}
