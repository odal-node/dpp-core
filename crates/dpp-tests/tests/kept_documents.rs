//! Documents that are kept, and have to prove themselves later.
//!
//! A version that a change replaced, the copy somebody else holds, the passport a second
//! one was derived from and a disclosure of unsold goods are all read when whoever wrote
//! them may be gone. Each crate tests its own part. Here each is signed, kept, read back
//! and held against what was signed.

use std::path::Path;

use chrono::{Duration, Utc};
use dpp_aas::build_unsold_goods_environment;
use dpp_crypto::cose::{sign_sign1, verify_sign1};
use dpp_crypto::jades::{CertificateRef, JadesHeader, prepare};
use dpp_crypto::jws::canonical::canonicalize;
use dpp_crypto::jws::verifier::verify_jws_with_payload;
use dpp_crypto::jws::{KeyAlgorithm, PublicKey, signer};
use dpp_crypto::keystore::KeyStore;
use dpp_domain::access::{ProductGroupAccessPolicy, redact_passport};
use dpp_domain::passport::{DerivationRef, LifeStatus, PassportRef, SecondLifeOperation};
use dpp_domain::ports::archive::{ArchivedVersionPort, stub::InMemoryArchive};
use dpp_domain::ports::backup::{BackupCopyPort, stub::InMemoryBackup};
use dpp_domain::schemas::lens::LensRegistry;
use dpp_domain::unsold_goods::{DISCLOSURE_SCHEMA_KEY, document_schemas};
use dpp_domain::{
    DisclosureSet, Passport, PassportStatus, ProductGroup, ProductGroupCatalog, UnsoldGoodsReport,
    validate_passport,
};
use dpp_tests::fixtures::{passport_with, unsold_goods_report};
use dpp_vc::frame_passport;
use dpp_vc::sd_jwt_vc::{self, Issuance, vct_for};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const KEY: &str = "issuer";
const ISSUER: &str = "https://dpp.example.com";

/// A store in Cargo's scratch directory, with one key and a passphrase of this run.
fn store(name: &str, algorithm: KeyAlgorithm) -> KeyStore {
    let file = format!("{name}-{}.json", uuid::Uuid::now_v7());
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(file);
    let store = KeyStore::create(&path, &uuid::Uuid::now_v7().to_string()).expect("a store");
    store.generate_key_with(KEY, algorithm).expect("a key");
    store
}

fn public_key(store: &KeyStore) -> PublicKey {
    store.load_key(KEY).expect("the key").public_key()
}

fn sign(store: &KeyStore, document: &Value) -> String {
    signer::sign(store, KEY, document, KEY).expect("signed")
}

/// What `jws` is a signature over, which `key` has to have made.
fn signed(jws: &str, key: &PublicKey) -> Vec<u8> {
    verify_jws_with_payload(jws, key).expect("it verifies")
}

/// Reads a document as it is stored, by the types of today.
fn read(document: Value) -> Passport {
    let case = format!("{} {}", document["productGroup"], document["schemaVersion"]);
    Passport::from_stored(document, &LensRegistry::new(), &ProductGroupCatalog::new())
        .unwrap_or_else(|e| panic!("{case}: {e}"))
}

/// A battery that is not published yet.
fn draft() -> Passport {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../dpp-domain/tests/fixtures/full-documents/battery.json");
    let mut data: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    // One from before the obligation: the document states fields that are not for one after.
    data.as_object_mut().unwrap().remove("placedOnMarketDate");
    let catalog = ProductGroupCatalog::new();
    serde_json::from_value(json!({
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
        "schemaVersion": catalog.current_schema_version("battery").unwrap(),
        "operatorIdentifier": "529900T8BM49AURSDO55",
        "productGroupData": data,
        "personalData": {
            "usageHistory.negativeEvents": { "held": "nothing" },
            "usageHistory.negativeEventsDescription": { "held": "nothing" },
            "usageHistory.operatingConditions.note": { "held": "nothing" },
        },
    }))
    .expect("a passport")
}

/// Publishes a draft and signs what the public sees of it.
fn publish(mut passport: Passport, store: &KeyStore) -> Passport {
    validate_passport(&passport).expect("a valid passport");
    passport
        .transition_to(PassportStatus::Published)
        .expect("published");
    passport.public_jws_signature = Some(sign(store, &public_view(&passport)));
    passport
}

/// What the public sees of a passport, without the signature over it.
fn public_view(passport: &Passport) -> Value {
    let mut view = serde_json::to_value(redact_passport(passport, DisclosureSet::PUBLIC)).unwrap();
    view.as_object_mut().unwrap().remove("publicJwsSignature");
    view
}

/// Each change of a published passport leaves the version it replaced in the archive. Years
/// later, and after the issuer has moved to another key, that version is the one that was
/// signed then, for whoever asks what the passport said on a day.
#[tokio::test]
async fn every_version_a_change_replaced_can_still_be_proven() {
    let store = store("archive", KeyAlgorithm::Ed25519);
    let key = public_key(&store);
    let archive = InMemoryArchive::new();
    let mut passport = publish(draft(), &store);
    let published = Utc::now();

    let mut replaced = Vec::new();
    for (day, status) in [
        (1, PassportStatus::Suspended),
        (2, PassportStatus::Published),
        (3, PassportStatus::Suspended),
    ] {
        let document = serde_json::to_value(&passport).unwrap();
        let at = published + Duration::days(day);
        let receipt = archive.archive(passport.id, &document, at).await;
        receipt.expect("archived");
        replaced.push((at, document));
        passport.transition_to(status).expect("a change");
        passport.public_jws_signature = Some(sign(&store, &public_view(&passport)));
    }
    store.rotate_key(KEY).expect("another key");

    let held = archive.versions(passport.id).await.unwrap();
    assert_eq!(held.len(), replaced.len());
    for (version, (at, document)) in held.iter().zip(&replaced) {
        assert_eq!(&version.doc, document);
        assert_eq!(
            version.content_hash,
            dpp_rules::canonical::content_hash(document).unwrap()
        );
        let on_the_day_before = archive.version_at(passport.id, *at - Duration::hours(1));
        assert_eq!(on_the_day_before.await.unwrap().as_ref(), Some(version));

        let then = read(version.doc.clone());
        assert_eq!(
            signed(then.public_jws_signature.as_deref().unwrap(), &key),
            canonicalize(&public_view(&then)).unwrap(),
            "what the public saw until {at}"
        );
    }
    let last = published + Duration::days(3);
    let now = archive.version_at(passport.id, last).await.unwrap();
    assert!(
        now.is_none(),
        "the live passport is the answer from then on"
    );
}

/// The types of today write an older document in another way than it was signed in: a lens
/// has moved a field, or a new one has its default. So the copy is proven by the document
/// inside its signature, and not by its own JSON. That document reads as the same passport.
#[tokio::test]
async fn a_back_up_of_any_age_is_the_passport_that_was_signed() {
    let store = store("back-up", KeyAlgorithm::Ed25519);
    let key = public_key(&store);
    let backup = InMemoryBackup::new();
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../dpp-domain/tests/fixtures/schema-compat");
    let mut copies = 0;
    let mut written_in_another_way = 0;
    for group in std::fs::read_dir(fixtures).expect("the frozen documents") {
        let group = group.unwrap().path();
        let name = group.file_name().unwrap().to_str().unwrap().to_owned();
        for file in std::fs::read_dir(&group).unwrap() {
            let file = file.unwrap().path();
            let version = file.file_stem().unwrap().to_str().unwrap();
            let version = version.strip_prefix('v').unwrap();
            let case = format!("{name} {version}");
            let data = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
            let document = passport_with(&ProductGroup::from_wire_tag(&name), version, data);
            let mut stored = document.clone();
            stored["jwsSignature"] = sign(&store, &document).into();

            let passport = read(stored);
            let receipt = backup.store(&passport, 10).await;
            let receipt = receipt.unwrap_or_else(|e| panic!("{case}: {e}"));
            let intact = backup.verify(passport.id, &receipt.content_hash).await;
            assert!(intact.unwrap().integrity_ok, "{case}");
            let other = backup.verify(passport.id, &"0".repeat(64)).await;
            assert!(!other.unwrap().integrity_ok, "{case}");

            let copy = backup.retrieve(passport.id).await.unwrap();
            let mut copy = copy.unwrap_or_else(|| panic!("{case}: no copy"));
            let signature = copy.jws_signature.take().expect("the signature is kept");
            let proven = signed(&signature, &key);
            assert_eq!(proven, canonicalize(&document).unwrap(), "{case}");
            let copy = serde_json::to_value(&copy).unwrap();
            let read_again = read(serde_json::from_slice(&proven).unwrap());
            assert_eq!(
                canonicalize(&serde_json::to_value(&read_again).unwrap()).unwrap(),
                canonicalize(&copy).unwrap(),
                "{case}"
            );
            copies += 1;
            written_in_another_way += usize::from(canonicalize(&copy).unwrap() != proven);
        }
    }
    assert!(copies >= 40, "only {copies} documents");
    assert!(
        written_in_another_way > 0,
        "no document is of an older form"
    );
}

/// A battery made from another names it by the signature over what the public saw, so a
/// reader can tell that passport from any later or altered one. The link is in each of these
/// forms the public gets.
#[test]
fn a_derived_passport_names_the_exact_one_it_came_from() {
    let store = store("derived", KeyAlgorithm::EcdsaP256);
    let key = public_key(&store);
    let pin = |passport: &Passport| {
        let signature = passport.public_jws_signature.as_deref().expect("signed");
        hex::encode(Sha256::digest(signature))
    };
    let first = publish(draft(), &store);

    let mut second = draft();
    second.life_status = Some(LifeStatus::Repurposed);
    second.derived_from = vec![DerivationRef {
        reference: PassportRef {
            uri: format!("{ISSUER}/dpp/{}", first.id),
            public_jws_hash: pin(&first),
        },
        operation: SecondLifeOperation::Repurposing,
    }];
    let link = serde_json::to_value(&second.derived_from).unwrap();
    let second = publish(second, &store);

    let policy = ProductGroupAccessPolicy::for_passport("battery", &second.schema_version);
    let vct = vct_for(second.product_group.clone(), &second.schema_version);
    let issued_at = Utc::now().timestamp();
    let credential = sd_jwt_vc::issue(
        &store,
        KEY,
        &serde_json::to_value(&second).unwrap(),
        &policy.expect("a policy"),
        &Issuance {
            issuer: ISSUER,
            vct: &vct,
            issued_at,
            expires_at: Some(issued_at + 3600),
            not_before: None,
            holder_key: None,
            status: None,
        },
    );
    let shown = credential.expect("a credential").present(&[]).unwrap();
    let now = Utc::now() + Duration::seconds(1);
    let claims = sd_jwt_vc::verify(
        &shown.serialise(),
        &key,
        &vct,
        now,
        None,
        Default::default(),
    );
    let view: Value = serde_json::from_slice(&signed(
        second.public_jws_signature.as_deref().unwrap(),
        &key,
    ))
    .unwrap();
    for (form, document) in [
        ("the public view", &view),
        ("JSON-LD", &frame_passport(view.clone())),
        ("the credential", &claims.expect("it verifies")["passport"]),
    ] {
        assert_eq!(document["derivedFrom"], link, "{form}");
        // Annex XIII point 4(c) of Regulation (EU) 2023/1542 keeps this from the public.
        assert!(document.get("lifeStatus").is_none(), "{form}");
    }

    // What the reader fetches is held against the link.
    let named = &second.derived_from[0].reference.public_jws_hash;
    assert_eq!(&pin(&first), named);
    let mut altered = first.clone();
    altered.product_name = "Another battery".into();
    altered.public_jws_signature = Some(sign(&store, &public_view(&altered)));
    assert_ne!(
        &pin(&altered),
        named,
        "signed by the same issuer, and another passport"
    );
}

/// The disclosure is what a reader has to rely on, so what is exported is read back from the
/// signed document and not from the program that made it.
#[test]
fn a_disclosure_of_unsold_goods_is_exported_as_it_was_signed() {
    let store = store("disclosure", KeyAlgorithm::EcdsaP384);
    let report = unsold_goods_report();
    let document = serde_json::to_value(&report).unwrap();
    let schemas = document_schemas();
    let (version, _) = schemas.latest(DISCLOSURE_SCHEMA_KEY).expect("a schema");
    schemas
        .validate(DISCLOSURE_SCHEMA_KEY, version, &document)
        .expect("a valid disclosure");

    let proven = signed(&sign(&store, &document), &public_key(&store));
    let read: UnsoldGoodsReport = serde_json::from_slice(&proven).expect("a disclosure");
    assert_eq!(read, report);
    let exported = |report: &UnsoldGoodsReport| {
        let shell = build_unsold_goods_environment(report, "disclosure", "urn:example:2027");
        serde_json::to_value(shell.expect("a shell")).unwrap()
    };
    assert_eq!(exported(&read), exported(&report));
}

/// One passport may go out as a JWS, in COSE and as a JAdES. Whoever checks one of them has
/// checked the same bytes as whoever checks another.
#[test]
fn three_signature_formats_carry_one_passport() {
    for algorithm in [
        KeyAlgorithm::Ed25519,
        KeyAlgorithm::EcdsaP256,
        KeyAlgorithm::EcdsaP384,
        KeyAlgorithm::EcdsaP521,
    ] {
        let store = store("formats", algorithm);
        let entry = store.load_key(KEY).unwrap();
        let passport = publish(draft(), &store);
        let view = public_view(&passport);
        let payload = canonicalize(&view).unwrap();

        let jws = passport.public_jws_signature.expect("signed");
        let cose = sign_sign1(
            &entry,
            &payload,
            KEY.as_bytes(),
            None,
            Some("application/json"),
        )
        .expect("a COSE message");
        let header = JadesHeader {
            alg: algorithm.jose_alg().to_owned(),
            iat: Utc::now().timestamp(),
            certificate: CertificateRef::thumbprint_of_der(b"a certificate"),
            content_type: Some("json".into()),
        };
        let prepared = prepare(&header, &payload).expect("prepared");
        let value = entry.sign(prepared.signing_input()).expect("a signature");
        let jades = prepared.assemble(&value).expect("a JAdES");

        let key = entry.public_key();
        assert_eq!(signed(&jws, &key), payload, "{algorithm:?}: JWS");
        assert_eq!(
            signed(jades.as_str(), &key),
            payload,
            "{algorithm:?}: JAdES"
        );
        let message = verify_sign1(&cose, &key).expect("it verifies");
        assert_eq!(message.payload, payload, "{algorithm:?}: COSE");

        store.rotate_key(KEY).expect("another key");
        let another = public_key(&store);
        assert!(
            verify_jws_with_payload(&jws, &another).is_err(),
            "{algorithm:?}"
        );
        assert!(
            verify_jws_with_payload(jades.as_str(), &another).is_err(),
            "{algorithm:?}"
        );
        assert!(verify_sign1(&cose, &another).is_err(), "{algorithm:?}");
    }
}
