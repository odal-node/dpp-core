//! One passport of every product group, from the JSON it arrives as to the end of its life.
//!
//! The crates each have their tests, and batteries and textiles have an end-to-end test of
//! their own. What none of them shows is one record going the whole way: that what one crate
//! hands on is what the next one takes, for a product group nobody wrote a scenario for.
//!
//! Each product starts from its document in `dpp-domain/tests/fixtures/full-documents`, which
//! states every field its group has. A group without a document fails the first test here, so
//! a new one cannot be left out.

use std::path::Path;
use std::sync::Arc;

use chrono::{Duration, Utc};
use dpp_aas::{AssetIdentity, build_aas_environment};
use dpp_crypto::jws::verifier::{resolve_verification_key, verify_jws};
use dpp_crypto::jws::{KeyAlgorithm, canonicalize};
use dpp_crypto::keystore::{KeyBackend, KeyStore};
use dpp_digital_link::{DigitalLink, build_qr_url};
use dpp_domain::access::{ProductGroupAccessPolicy, redact_passport};
use dpp_domain::compliance::{ComplianceResult, ComplianceStatus};
use dpp_domain::ports::identity::IdentityPort;
use dpp_domain::ports::registry_sync::{
    RegisteringOperator, RegistrationGranularity, RegistrationRequest,
};
use dpp_domain::schemas::lens::LensRegistry;
use dpp_domain::{
    DisclosureSet, OperatorRole, PASSPORT_PROOF_FIELDS, Passport, PassportStatus,
    ProductGroupCatalog, TransferChain, TransferReason, TransferRecord,
};
use dpp_tests::fixtures::{make_operator, make_subject};
use dpp_vc::LocalIdentityService;
use dpp_vc::credential::{
    CredentialBuilder, CredentialRole, VerificationResult, authenticate_access_credential,
    sign_access_credential, verify_credential_claims,
};
use dpp_vc::jsonld::{frame_passport, strip_context};
use dpp_vc::sd_jwt_vc::{self, Issuance, vct_for};
use serde_json::{Value, json};

const BASE: &str = "https://dpp.example.com";
const ISSUER: &str = "did:web:dpp.example.com";

/// Every product group that has a full document, with the document.
fn products() -> Vec<(String, Value)> {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../dpp-domain/tests/fixtures/full-documents");
    let mut products: Vec<(String, Value)> = std::fs::read_dir(&dir)
        .expect("the full documents")
        .map(|entry| entry.expect("an entry").path())
        .map(|path| {
            let text = std::fs::read_to_string(&path).expect("a document");
            let group = path.file_stem().unwrap().to_str().unwrap().to_owned();
            (group, serde_json::from_str(&text).expect("JSON"))
        })
        .collect();
    products.sort_by(|a, b| a.0.cmp(&b.0));
    products
}

/// The JSON a passport of `group` arrives as: what a person states, and nothing a program
/// works out later.
fn arriving(group: &str, data: &Value) -> Value {
    let catalog = ProductGroupCatalog::new();
    let version = catalog
        .current_schema_version(group)
        .expect("a known group");
    let now = Utc::now();
    let mut record = json!({
        "id": uuid::Uuid::now_v7(),
        "productName": format!("Every field of {group}"),
        "productGroup": group,
        "manufacturer": {
            "name": "Example GmbH",
            "address": "Example Str. 1, 10115 Berlin",
            "country": "DE",
        },
        "materials": [{ "name": "Steel", "weightKg": 1.5, "recycledPct": 20.0 }],
        "granularity": "item",
        "batchId": "LOT-1",
        "carrierSerial": "SN/1%2",
        "status": "draft",
        "createdAt": now,
        "updatedAt": now,
        "schemaVersion": version,
        "operatorIdentifier": "529900T8BM49AURSDO55",
        "facility": {
            "scheme": "gln", "value": "4012345000009", "name": "Plant 1", "country": "DE",
        },
        "productGroupData": data,
    });
    // The full document states fields the guidance bars from a passport that is owed, so this
    // battery is one from before the obligation.
    if group == "battery" {
        record["placedOnMarketDate"] = "2027-02-17".into();
        record["productGroupData"]
            .as_object_mut()
            .expect("an object")
            .remove("placedOnMarketDate");
    }
    record
}

fn stored_and_read(passport: &Passport) -> Passport {
    let text = serde_json::to_string(passport).expect("a passport is JSON");
    let read = Passport::from_stored(
        serde_json::from_str(&text).expect("JSON"),
        &LensRegistry::new(),
        &ProductGroupCatalog::new(),
    )
    .expect("a stored passport reads");
    assert!(read.left_out.is_empty(), "{:?}", read.left_out.pointers());
    assert_eq!(
        serde_json::to_value(&read).unwrap(),
        serde_json::to_value(passport).unwrap(),
        "what was read is not what was stored"
    );
    read
}

/// Every member name in a JSON value, by its path.
fn paths(value: &Value, at: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(members) => {
            for (name, member) in members {
                let path = format!("{at}/{name}");
                paths(member, &path, out);
                out.push(path);
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                paths(item, &format!("{at}/{i}"), out);
            }
        }
        _ => {}
    }
}

fn count(value: &Value) -> usize {
    let mut found = Vec::new();
    paths(value, "", &mut found);
    found.len()
}

#[test]
fn every_group_that_makes_passports_is_followed() {
    let followed: Vec<String> = products().into_iter().map(|(group, _)| group).collect();
    let catalog = ProductGroupCatalog::new();
    let mut known: Vec<String> = catalog
        .all()
        .iter()
        .map(|descriptor| descriptor.key.clone())
        // A yearly report about many products, and not a passport.
        .filter(|key| key != "unsold-goods")
        .collect();
    known.sort();
    assert_eq!(followed, known);
}

#[tokio::test]
async fn each_product_group_goes_the_whole_way() {
    // Cargo's scratch directory, inside `target`, and a new passphrase per run.
    let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("journey-{}.json", uuid::Uuid::now_v7()));
    let store =
        Arc::new(KeyStore::create(&path, &uuid::Uuid::now_v7().to_string()).expect("a store"));
    for algorithm in [
        KeyAlgorithm::Ed25519,
        KeyAlgorithm::EcdsaP256,
        KeyAlgorithm::EcdsaP384,
        KeyAlgorithm::EcdsaP521,
    ] {
        for (group, data) in products() {
            follow(&group, &data, algorithm, &store).await;
        }
    }
    std::fs::remove_file(&path).expect("the store is removed");
}

async fn follow(group: &str, data: &Value, algorithm: KeyAlgorithm, store: &Arc<KeyStore>) {
    let case = format!("{group}, {algorithm:?}");
    let key_id = case.as_str();

    // It arrives as JSON. Nothing that was stated is lost.
    let arrived = arriving(group, data);
    let mut passport: Passport =
        serde_json::from_value(arrived.clone()).unwrap_or_else(|e| panic!("{case}: {e}"));
    passport
        .validate()
        .unwrap_or_else(|e| panic!("{case}: {e}"));
    let kept = serde_json::to_value(&passport).unwrap();
    let mut stated = Vec::new();
    paths(&arrived, "", &mut stated);
    for path in stated {
        assert!(kept.pointer(&path).is_some(), "{case}: {path} was dropped");
    }

    // It is assessed, and the answer is bound to this data.
    passport
        .attach_compliance_result(ComplianceResult {
            compliance_status: ComplianceStatus::NotAssessed,
            ..ComplianceResult::default()
        })
        .unwrap_or_else(|e| panic!("{case}: {e}"));

    // It gets a label, and the label says which unit it is on.
    let label = build_qr_url(BASE, &passport)
        .unwrap_or_else(|e| panic!("{case}: {e}"))
        .unwrap_or_else(|| panic!("{case}: no label"));
    let scanned = DigitalLink::parse(&label).unwrap_or_else(|e| panic!("{case}: {label}: {e}"));
    assert_eq!(scanned.serial(), Some("SN/1%2"), "{case}: {label}");
    assert_eq!(
        scanned.carrier_qualifier(),
        passport.carrier_qualifier(),
        "{case}"
    );
    passport.qr_code_url = Some(label);

    // It is published once, and its content is fixed from then on.
    passport
        .transition_to(PassportStatus::Published)
        .unwrap_or_else(|e| panic!("{case}: {e}"));
    assert!(
        passport.retention_locked && passport.published_at.is_some(),
        "{case}"
    );
    let passport = stored_and_read(&passport);

    // It is signed, for those who may see all of it and for everybody.
    store.generate_key_with(key_id, algorithm).expect("a key");
    let signer = LocalIdentityService::new(store.clone(), key_id.to_owned(), BASE.to_owned());
    let whole = serde_json::to_value(&passport).unwrap();
    let public = serde_json::to_value(redact_passport(&passport, DisclosureSet::PUBLIC)).unwrap();
    let signed = signer.sign_passport(passport.id, &whole).await.unwrap();
    let shown = signer.sign_passport(passport.id, &public).await.unwrap();
    assert_eq!(signed.issuer_did, ISSUER, "{case}");
    assert!(
        signer.verify_signature(&signed.jws, &whole).await.unwrap(),
        "{case}"
    );
    assert!(
        signer.verify_signature(&shown.jws, &public).await.unwrap(),
        "{case}"
    );
    let mut changed = public.clone();
    changed["productName"] = "Something else".into();
    assert!(
        !signer.verify_signature(&shown.jws, &changed).await.unwrap(),
        "{case}"
    );
    assert!(
        !signer.verify_signature(&shown.jws, &whole).await.unwrap(),
        "{case}"
    );

    // JSON-LD puts a context around it and takes nothing away.
    assert_eq!(
        strip_context(frame_passport(public.clone())),
        public,
        "{case}"
    );

    // A repairer shows a credential and sees more than everybody does, and an authority at
    // least as much as the repairer.
    let did_document = signer.own_did_document().await.unwrap();
    let seen_by = |role: CredentialRole| {
        let subject = make_subject(
            "did:web:reader.example.com",
            "Reader",
            role,
            vec![passport.product_group.catalog_key().to_owned()],
        );
        let credential = CredentialBuilder::new(ISSUER.to_owned(), subject)
            .expires_in_days(30)
            .build();
        let token = sign_access_credential(&credential, store.as_ref(), key_id).expect("a token");
        let read = authenticate_access_credential(&token, &did_document)
            .unwrap_or_else(|e| panic!("{case}: {e:?}"));
        match verify_credential_claims(&read, Some(group), &[], Utc::now()) {
            VerificationResult::Valid { role, .. } => {
                let classes = passport.product_group.classes_for(&role);
                serde_json::to_value(redact_passport(&passport, classes)).unwrap()
            }
            other => panic!("{case}: {other:?}"),
        }
    };
    let repairer = seen_by(CredentialRole::AuthorisedRepairer);
    let authority = seen_by(CredentialRole::MarketSurveillanceAuthority);
    assert!(count(&public) <= count(&repairer), "{case}");
    assert!(count(&public) < count(&authority), "{case}");
    let mut public_paths = Vec::new();
    paths(&public, "", &mut public_paths);
    for path in &public_paths {
        for view in [&repairer, &authority] {
            assert!(
                view.pointer(path).is_some(),
                "{case}: only the public sees {path}"
            );
        }
    }

    // It is stored with its signatures. As a credential of its own it conceals what is not
    // public, and gives it all back to whoever holds every disclosure.
    let mut stored = whole.clone();
    stored["jwsSignature"] = signed.jws.clone().into();
    stored["publicJwsSignature"] = shown.jws.clone().into();
    let policy = ProductGroupAccessPolicy::for_passport(
        passport.product_group.catalog_key(),
        &passport.schema_version,
    )
    .expect("a policy");
    let vct = vct_for(passport.product_group.clone(), &passport.schema_version);
    let issued_at = Utc::now().timestamp();
    let concealed = sd_jwt_vc::issue(
        store.as_ref(),
        key_id,
        &stored,
        &policy,
        &Issuance {
            issuer: BASE,
            vct: &vct,
            issued_at,
            expires_at: Some(issued_at + 3600),
            not_before: None,
            holder_key: None,
            status: None,
        },
    )
    .unwrap_or_else(|e| panic!("{case}: {e:?}"));
    let key = store.load_key(key_id).unwrap().public_key();
    let read = |token: &str| {
        let now = Utc::now() + Duration::seconds(1);
        sd_jwt_vc::verify(token, &key, &vct, now, None, Default::default())
            .unwrap_or_else(|e| panic!("{case}: {e:?}"))["passport"]
            .clone()
    };
    // All but two things. A signature of the passport contains the text it signs, so a reader
    // with fewer disclosures would find the rest in it. The hash over the product data lets such
    // a reader check a guess, and whoever holds every disclosure can compute it.
    let mut expected = stored;
    for proof in PASSPORT_PROOF_FIELDS {
        expected.as_object_mut().unwrap().remove(*proof);
    }
    let hash = expected["complianceResult"]
        .as_object_mut()
        .and_then(|result| result.remove("inputHash"));
    let given_back = read(&concealed.serialise());
    let covered = json!({
        "productGroupKey": passport.product_group.catalog_key(),
        "productGroupData": given_back["productGroupData"],
    });
    let computed = dpp_rules::canonical::content_hash(&covered).unwrap();
    assert_eq!(hash, Some(Value::String(computed)), "{case}");
    // Signing writes 20.0 as 20, so the canonical forms are compared.
    assert_eq!(
        canonicalize(&given_back).unwrap(),
        canonicalize(&expected).unwrap(),
        "{case}: with every disclosure"
    );
    let bare = read(&concealed.present(&[]).unwrap().serialise());
    assert!(
        count(&bare) < count(&whole),
        "{case}: nothing was concealed"
    );
    let everybody = public.pointer("/facility").is_some();
    assert_eq!(bare.pointer("/facility").is_some(), everybody, "{case}");

    // It is exported as an Asset Administration Shell.
    let identity = AssetIdentity::from_passport(&passport).expect("an identity");
    let shell = build_aas_environment(&passport, identity, DisclosureSet::PUBLIC)
        .unwrap_or_else(|e| panic!("{case}: {e}"));
    let shell = serde_json::to_string(&shell).unwrap();
    assert!(shell.contains(&passport.id.to_string()), "{case}");

    // It is registered under what its label says.
    let request = RegistrationRequest::from_published_passport(
        &passport,
        RegisteringOperator {
            legal_name: "Example GmbH",
            country: "DE",
            identifier_scheme: "lei",
        },
        RegistrationGranularity::Item,
    )
    .unwrap_or_else(|e| panic!("{case}: {e}"));
    assert_eq!(request.item_serial.as_deref(), Some("SN/1%2"), "{case}");
    let identifier = request.product_identifier.as_ref().expect("an identifier");
    dpp_registry::ProductIdentifier::try_from(identifier)
        .unwrap_or_else(|e| panic!("{case}: {e:?}"))
        .validate()
        .unwrap_or_else(|e| panic!("{case}: {e:?}"));

    hand_over(key_id, &passport, store.as_ref());

    // The key is changed, and what it signed stays good. If the key is lost to somebody else
    // it does not.
    store.rotate_key(key_id).expect("a new key");
    assert!(
        signer.verify_signature(&shown.jws, &public).await.unwrap(),
        "{case}: rotated"
    );
    let after = signer.sign_passport(passport.id, &public).await.unwrap();
    assert!(
        signer.verify_signature(&after.jws, &public).await.unwrap(),
        "{case}"
    );
    store.revoke_and_rotate(key_id).expect("a new key");
    let document = signer.own_did_document().await.unwrap();
    assert!(
        resolve_verification_key(&document, &after.jws).is_none(),
        "{case}: revoked"
    );
    assert!(
        resolve_verification_key(&document, &shown.jws).is_some(),
        "{case}: archived"
    );

    end(&case, passport);
}

/// The product changes hands, and both sides sign the same statement.
fn hand_over(case: &str, passport: &Passport, store: &dyn KeyBackend) {
    let maker = make_operator(
        "did:web:maker.example.com",
        "Maker",
        OperatorRole::Manufacturer,
        "DE",
    );
    let recycler = make_operator(
        "did:web:recycler.example.com",
        "Recycler",
        OperatorRole::Recycler,
        "NL",
    );
    let mut record = TransferRecord {
        transfer_id: uuid::Uuid::now_v7(),
        passport_id: passport.id,
        from_operator: maker.clone(),
        to_operator: recycler,
        reason: TransferReason::WasteHandover,
        from_signature: None,
        node_acceptance_attestation: None,
        initiated_at: Utc::now(),
        effective_at: None,
        evidence_refs: None,
        completed_at: None,
        rejected_at: None,
        cancelled_at: None,
        notes: None,
    };
    let sign = |record: &TransferRecord| {
        dpp_crypto::jws::signer::sign(store, case, &record.signing_payload(), case).expect("signed")
    };
    record.from_signature = Some(sign(&record));
    let mut chain = TransferChain::new(passport.id, maker.clone());
    chain
        .initiate_transfer(record.clone())
        .unwrap_or_else(|e| panic!("{case}: {e}"));
    assert_eq!(
        chain.current_operator().did,
        maker.did,
        "{case}: not taken over yet"
    );
    chain
        .complete_pending(sign(&record))
        .unwrap_or_else(|e| panic!("{case}: {e}"));
    assert_eq!(chain.current_operator().name, "Recycler", "{case}");

    let stored = serde_json::to_value(&chain).unwrap();
    let chain = TransferChain::from_value(&stored).unwrap_or_else(|e| panic!("{case}: {e}"));
    let done = &chain.records()[0];
    let key = store.load_key(case).unwrap().public_key();
    for signature in [&done.from_signature, &done.node_acceptance_attestation] {
        let signature = signature.as_deref().expect("both signed");
        verify_jws(signature, &key).unwrap_or_else(|e| panic!("{case}: {e}"));
    }
}

/// It is withdrawn and put back, corrected by a successor, and then nothing changes it.
fn end(case: &str, mut passport: Passport) {
    let content = passport.product_group_data.clone();
    let first_published = passport.published_at;
    for status in [PassportStatus::Suspended, PassportStatus::Published] {
        passport
            .transition_to(status)
            .unwrap_or_else(|e| panic!("{case}: {e}"));
    }
    assert_eq!(passport.published_at, first_published, "{case}");
    assert_eq!(passport.product_group_data, content, "{case}");
    passport
        .transition_to(PassportStatus::Superseded)
        .unwrap_or_else(|e| panic!("{case}: {e}"));
    let mut passport = stored_and_read(&passport);
    for status in [
        PassportStatus::Draft,
        PassportStatus::Published,
        PassportStatus::Suspended,
        PassportStatus::Retired,
        PassportStatus::Deactivated,
    ] {
        assert!(
            passport.transition_to(status.clone()).is_err(),
            "{case}: {status:?} after the end"
        );
    }
}
