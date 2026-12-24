//! The reply of the registry's record routes.

use serde_json::json;

use crate::{Granularity, RegistrationDetails, RegistryStatusCode};

/// The members the published `DPPRegistrationDetails` requires, and no other.
fn required_only() -> serde_json::Value {
    json!({
        "uniqueProductIdentifier": "https://example.com/dpp/battery/0001",
        "uniqueRegistrationIdentifier": "URI-JBSW-Y3DP-EHPK-3PXP-7K5A-7",
        "productGroup": "BATTERIES",
        "granularityLevel": "item",
        "registrationDate": "2026-11-24T09:00:00Z",
        "status": "registered",
        "currentVersion": 2,
        "registrationVersion": 1,
        "lastUpdated": "2026-11-25T09:00:00Z",
    })
}

#[test]
fn a_record_with_only_the_required_members_is_read() {
    let record: RegistrationDetails = serde_json::from_value(required_only()).unwrap();
    assert_eq!(record.granularity_level, Granularity::Item);
    assert_eq!(record.status, RegistryStatusCode::Registered);
    assert_eq!(
        (record.current_version, record.registration_version),
        (2, 1)
    );
    assert_eq!(serde_json::to_value(&record).unwrap(), required_only());
}

#[test]
fn each_optional_member_is_kept() {
    let mut full = required_only();
    for (member, value) in [
        ("productSubGroup", "EVB"),
        ("modelIdentifier", "yyy-111"),
        ("batchIdentifier", "xxx-000"),
        ("expirationDate", "2036-11-24T09:00:00Z"),
    ] {
        full[member] = json!(value);
    }
    let record: RegistrationDetails = serde_json::from_value(full.clone()).unwrap();
    assert_eq!(serde_json::to_value(&record).unwrap(), full);
}

/// The document types the status as text and lists no values, so one that is new to this
/// crate must not cost the caller the rest of the record.
#[test]
fn a_status_with_no_name_here_is_kept_as_sent() {
    let mut sent = required_only();
    sent["status"] = json!("ACTIVE");
    let record: RegistrationDetails = serde_json::from_value(sent).unwrap();
    assert_eq!(
        record.status,
        RegistryStatusCode::Unrecognised("ACTIVE".into())
    );
}
