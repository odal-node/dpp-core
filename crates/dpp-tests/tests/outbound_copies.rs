//! Copies of a passport that leave whoever issued it, and cannot be called back.
//!
//! Each crate tests its own part. What a reader depends on is the parts together: that
//! what may identify a person is in no copy the public gets, that a copy taken for later
//! says until when it is good, and that a credential handed out can still be withdrawn.

use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use dpp_aas::{AssetIdentity, build_aas_environment};
use dpp_crypto::keystore::KeyStore;
use dpp_domain::access::{ProductGroupAccessPolicy, redact_passport};
use dpp_domain::ports::registry_sync::{
    RegisteringOperator, RegistrationGranularity, RegistrationRequest,
};
use dpp_domain::{DisclosureSet, Passport, PassportStatus, ProductGroupCatalog, validate_passport};
use dpp_vc::sd_jwt_vc::{self, Issuance, vct_for};
use dpp_vc::token_status_list::{
    Status, StatusListIssuance, StatusListToken, StatusReference, TokenStatusList,
    sign_status_list_token,
};
use dpp_vc::{SnapshotBound, verify_snapshot_bound};
use serde_json::{Value, json};

const KEY: &str = "issuer";
const ISSUER: &str = "https://dpp.example.com";

/// Text a person wrote about one battery, which could name somebody.
const WRITTEN_BY_A_PERSON: [&str; 2] = ["PROBE-ACCIDENT-NOTE", "PROBE-READING-NOTE"];

/// A published battery whose two marked fields have a value and a statement.
fn battery() -> Passport {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../dpp-domain/tests/fixtures/full-documents/battery.json");
    let mut data: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    // One from before the obligation: the document states fields that are not for one after.
    data.as_object_mut().unwrap().remove("placedOnMarketDate");
    data["usageHistory"]["negativeEvents"] = json!([WRITTEN_BY_A_PERSON[0]]);
    data["usageHistory"]["operatingConditions"][0]["note"] = WRITTEN_BY_A_PERSON[1].into();
    let version = ProductGroupCatalog::new()
        .current_schema_version("battery")
        .unwrap()
        .to_owned();
    let nothing = json!({ "held": "nothing" });
    let mut passport: Passport = serde_json::from_value(json!({
        "id": uuid::Uuid::now_v7(),
        "productName": "Battery",
        "productGroup": "battery",
        "manufacturer": { "name": "Example GmbH", "address": "Example Str. 1", "country": "DE" },
        "materials": [],
        "granularity": "item",
        "carrierSerial": "SN1",
        "status": "draft",
        "createdAt": Utc::now(),
        "updatedAt": Utc::now(),
        "placedOnMarketDate": "2027-02-17",
        "schemaVersion": version,
        "operatorIdentifier": "529900T8BM49AURSDO55",
        "qrCodeUrl": "https://dpp.example.com/01/09506000134352/21/SN1",
        "facility": {
            "scheme": "gln", "value": "4012345000009", "name": "Plant 1", "country": "DE",
        },
        "productGroupData": data,
        "personalData": {
            "usageHistory.negativeEvents": nothing,
            "usageHistory.negativeEventsDescription": nothing,
            "usageHistory.operatingConditions.note": nothing,
        },
    }))
    .expect("a passport");
    validate_passport(&passport).expect("a valid passport");
    passport
        .transition_to(PassportStatus::Published)
        .expect("a published passport");
    passport
}

/// A store in Cargo's scratch directory, with one key and a passphrase of this run.
fn store(name: &str) -> KeyStore {
    let file = format!("{name}-{}.json", uuid::Uuid::now_v7());
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(file);
    let store = KeyStore::create(&path, &uuid::Uuid::now_v7().to_string()).expect("a store");
    store.generate_key(KEY).expect("a key");
    store
}

fn credential(store: &KeyStore, passport: &Passport, status: Option<&StatusReference>) -> String {
    let policy = ProductGroupAccessPolicy::for_passport("battery", &passport.schema_version)
        .expect("a policy");
    let issued_at = Utc::now().timestamp();
    sd_jwt_vc::issue(
        store,
        KEY,
        &serde_json::to_value(passport).unwrap(),
        &policy,
        &Issuance {
            issuer: ISSUER,
            vct: &vct_for(passport.product_group.clone(), &passport.schema_version),
            issued_at,
            expires_at: Some(issued_at + 3600),
            not_before: None,
            holder_key: None,
            status,
        },
    )
    .expect("a credential")
    .present(&[])
    .expect("with nothing disclosed")
    .serialise()
}

/// The claims of a credential that verifies.
fn claims(store: &KeyStore, passport: &Passport, credential: &str) -> Value {
    let key = store.load_key(KEY).unwrap().public_key();
    let vct = vct_for(passport.product_group.clone(), &passport.schema_version);
    let now = Utc::now() + Duration::seconds(1);
    let claims = sd_jwt_vc::verify(credential, &key, &vct, now, None, Default::default());
    Value::Object(claims.expect("it verifies"))
}

#[test]
fn what_may_name_a_person_is_in_no_copy_the_public_gets() {
    let passport = battery();
    let store = store("personal-data");
    let whole = serde_json::to_string(&passport).unwrap();
    let identity = AssetIdentity::from_passport(&passport).expect("an identity");
    let request = RegistrationRequest::from_published_passport(
        &passport,
        RegisteringOperator {
            legal_name: "Example GmbH",
            country: "DE",
            identifier_scheme: "lei",
        },
        RegistrationGranularity::Item,
    )
    .expect("a request");
    let copies = [
        (
            "the public view",
            serde_json::to_string(&redact_passport(&passport, DisclosureSet::PUBLIC)).unwrap(),
        ),
        (
            "the credential",
            claims(&store, &passport, &credential(&store, &passport, None)).to_string(),
        ),
        (
            "the asset administration shell",
            serde_json::to_string(
                &build_aas_environment(&passport, identity, DisclosureSet::PUBLIC)
                    .expect("a shell"),
            )
            .unwrap(),
        ),
        ("the registration", format!("{request:?}")),
    ];
    for note in WRITTEN_BY_A_PERSON {
        assert!(whole.contains(note), "{note} is in the passport itself");
        for (name, copy) in &copies {
            assert!(!copy.contains(note), "{note} is in {name}");
        }
    }
    // Nor is the operator's statement about them: it says which record holds the rest.
    for (name, copy) in &copies {
        assert!(!copy.contains("personalData"), "{name}");
    }
}

/// The copy the public keeps for the day the issuer is gone. It is checked with the key it
/// was signed with, also after the issuer has moved to another one.
#[test]
fn a_copy_taken_for_later_says_until_when_it_is_good() {
    let passport = battery();
    let store = store("snapshot");
    let taken = Utc::now();
    let until = taken + Duration::days(7);
    let mut copy = serde_json::to_value(redact_passport(&passport, DisclosureSet::PUBLIC)).unwrap();
    copy["publicJwsSignature"] = dpp_crypto::jws::signer::sign(&store, KEY, &copy, KEY)
        .expect("the passport's own signature")
        .into();
    copy["asOf"] = json!(taken);
    copy["validUntil"] = json!(until);
    copy["snapshotJwsSignature"] = dpp_crypto::jws::signer::sign(&store, KEY, &copy, KEY)
        .expect("the copy's signature")
        .into();

    let key = store.load_key(KEY).unwrap().public_key();
    store.rotate_key(KEY).expect("another key");
    let read = |copy: &Value, now: DateTime<Utc>| verify_snapshot_bound(copy, &key, now);
    assert!(matches!(
        read(&copy, taken + Duration::days(6)),
        SnapshotBound::Current { .. }
    ));
    assert!(read(&copy, until + Duration::days(1)).is_expired());

    let mut extended = copy.clone();
    extended["validUntil"] = json!(until + Duration::days(365));
    let mut changed = copy.clone();
    changed["productName"] = "Another battery".into();
    for forged in [extended, changed] {
        assert!(matches!(read(&forged, taken), SnapshotBound::Unproven(_)));
    }
}

/// A passport handed out as a credential is withdrawn by its entry in a list, which leaves
/// the credential itself, and every other one, as they were.
#[test]
fn a_passport_credential_can_be_withdrawn_after_it_was_handed_out() {
    let passport = battery();
    let store = store("status");
    let uri = format!("{ISSUER}/status/1");
    let mut list = TokenStatusList::new(2, 64).expect("a list");
    let handed_out = [3, 4].map(|idx| {
        let reference = StatusReference {
            idx,
            uri: uri.clone(),
        };
        credential(&store, &passport, Some(&reference))
    });
    let key = store.load_key(KEY).unwrap().public_key();
    let statuses = |list: &TokenStatusList| {
        let now = Utc::now() + Duration::seconds(1);
        let issuance = StatusListIssuance {
            uri: &uri,
            issued_at: Utc::now().timestamp(),
            expires_at: None,
            ttl: None,
        };
        let token = sign_status_list_token(&store, KEY, list, &issuance).expect("a token");
        let token = StatusListToken::verify(&token, &key, now).expect("it verifies");
        handed_out.each_ref().map(|credential| {
            let claims = claims(&store, &passport, credential);
            assert_eq!(claims["passport"]["id"], json!(passport.id),);
            let reference = StatusReference::from_claims(claims.as_object().unwrap())
                .expect("a reference that reads")
                .expect("the credential names its entry");
            token.status(&reference, now).expect("a status")
        })
    };

    assert_eq!(statuses(&list), [Status::Valid, Status::Valid]);
    list.set(3, 1).expect("revoked");
    assert_eq!(statuses(&list), [Status::Revoked, Status::Valid]);
    list.set(4, 2).expect("suspended");
    assert_eq!(statuses(&list), [Status::Revoked, Status::Suspended]);
}
