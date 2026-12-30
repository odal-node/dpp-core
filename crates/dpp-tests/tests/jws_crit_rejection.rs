//! Every signature check built on `dpp-crypto` refuses a JWS whose protected
//! header carries `crit` (RFC 7515 clause 4.1.11).
//!
//! `dpp-crypto` has two verifiers, and its own tests cover both of them
//! directly. This file covers what is built on top of them, because a check
//! added to a verifier protects a caller only while that caller still reaches
//! it: the snapshot bound, the access credential, the local identity service,
//! an SD-JWT VC, and a ruleset bundle verified through an adapter over the
//! crate's verifier.
//!
//! Each path gets a control and a refusal. Both tokens are built by hand with a
//! genuine signature, and they differ only in `crit`, so a refusal can only be
//! the `crit`. A control that failed would make every refusal here meaningless.

use std::collections::BTreeMap;
use std::sync::Arc;

use base64::Engine;
use chrono::{TimeZone, Utc};
use dpp_crypto::jws::{JwsError, KeyAlgorithm, PublicKey, canonicalize, verifier::verify_jws};
use dpp_crypto::keystore::KeyStore;
use dpp_crypto::sd_jwt::SdJwt;
use dpp_domain::ProductGroup;
use dpp_domain::access::ProductGroupAccessPolicy;
use dpp_domain::ports::identity::IdentityPort;
use dpp_rules::bundle::{
    AcceptancePolicy, JwsVerify, PinnedKey, RulesetError, RulesetManifest, SignedBundle,
    content_hash, verify_bundle,
};
use dpp_tests::fixtures::make_subject;
use dpp_vc::credential::{AuthenticationFailure, authenticate_access_credential};
use dpp_vc::jose::VerifyOptions;
use dpp_vc::sd_jwt_vc::{Issuance, issue, verify};
use dpp_vc::{
    CredentialBuilder, CredentialRole, LocalIdentityService, SD_JWT_VC_TYP, SdJwtVcError,
    SnapshotBound, VerificationResult, build_did_document, vct_for, verify_snapshot_bound,
};
use serde_json::{Value, json};

const KEY_ID: &str = "crit-key";
const BASE_URL: &str = "https://authority.example";
/// What `build_did_document` derives from [`BASE_URL`].
const ISSUER_DID: &str = "did:web:authority.example";

/// The protected header with no `crit`: what every producer in this workspace
/// writes.
fn plain() -> Value {
    json!({"alg": "EdDSA"})
}

/// The same header plus a critical extension this workspace does not implement.
fn crit() -> Value {
    json!({"alg": "EdDSA", "crit": ["b64"], "b64": false})
}

fn temp_store(label: &str) -> KeyStore {
    let path = std::env::temp_dir().join(format!("test-{label}-{}.json", uuid::Uuid::now_v7()));
    let store = KeyStore::create(path, &uuid::Uuid::now_v7().to_string()).expect("open store");
    store.generate_key(KEY_ID).expect("generate key");
    store
}

fn public_key(store: &KeyStore) -> PublicKey {
    store.load_key(KEY_ID).expect("load key").public_key()
}

fn public_key_b64(store: &KeyStore) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(public_key(store).as_bytes())
}

/// A compact JWS carrying a genuine signature over `header` and `payload`, with
/// the `kid` this workspace issues added so a verifier selects the key the way
/// it does for its own tokens: the DID URL of the key's verification method.
fn forge(store: &KeyStore, header: &Value, payload: &[u8]) -> String {
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let key = store.load_key(KEY_ID).expect("load key");
    let thumbprint = store
        .public_key(KEY_ID)
        .expect("public key")
        .thumbprint_uri()
        .expect("thumbprint");
    let mut header = header.clone();
    header["kid"] = json!(format!("{ISSUER_DID}#{thumbprint}"));
    let signing_input = format!(
        "{}.{}",
        b64.encode(serde_json::to_vec(&header).expect("header serialises")),
        b64.encode(payload),
    );
    let signature = key
        .sign(signing_input.as_bytes())
        .expect("an unrevoked key signs");
    format!("{signing_input}.{}", b64.encode(signature))
}

// ── Snapshot bound ───────────────────────────────────────────────────────────

fn snapshot(store: &KeyStore, header: &Value) -> Value {
    let mut document = json!({
        "id": "0192f3c0-0000-7000-8000-000000000000",
        "status": "active",
        "asOf": "2026-10-01T00:00:00Z",
        "validUntil": "2026-12-01T00:00:00Z",
    });
    let proof = forge(
        store,
        header,
        &canonicalize(&document).expect("document canonicalises"),
    );
    document["snapshotJwsSignature"] = json!(proof);
    document
}

#[test]
fn a_snapshot_proof_with_crit_proves_nothing() {
    let store = temp_store("crit-snapshot");
    let key = public_key(&store);
    let now = Utc.with_ymd_and_hms(2026, 10, 5, 0, 0, 0).unwrap();

    assert!(
        matches!(
            verify_snapshot_bound(&snapshot(&store, &plain()), &key, now),
            SnapshotBound::Current { .. }
        ),
        "control: the same snapshot without crit must verify"
    );
    assert!(matches!(
        verify_snapshot_bound(&snapshot(&store, &crit()), &key, now),
        SnapshotBound::Unproven(_)
    ));
}

// ── Access credential ────────────────────────────────────────────────────────

/// An access credential signed under `header`, typed as the VC-JWT a verifier
/// requires, so `crit` is the only thing the cases differ by.
fn access_credential(store: &KeyStore, header: &Value) -> String {
    let mut header = header.clone();
    header["typ"] = json!("vc+jwt");
    header["cty"] = json!("vc");
    let credential = CredentialBuilder::new(
        ISSUER_DID.into(),
        make_subject(
            "did:web:repairer.example",
            "Repairs GmbH",
            CredentialRole::AuthorisedRepairer,
            vec!["battery".into()],
        ),
    )
    .expires_in_days(30)
    .build();
    forge(
        store,
        &header,
        &serde_json::to_vec(&credential).expect("credential serialises"),
    )
}

#[test]
fn an_access_credential_with_crit_does_not_authenticate() {
    let store = temp_store("crit-credential");
    let document = build_did_document(&store, BASE_URL, KEY_ID).expect("did document");

    assert!(
        authenticate_access_credential(&access_credential(&store, &plain()), &document).is_ok(),
        "control: the same credential without crit must authenticate"
    );
    assert!(matches!(
        authenticate_access_credential(&access_credential(&store, &crit()), &document),
        Err(VerificationResult::InvalidSignature(
            AuthenticationFailure::Unverifiable { .. }
        ))
    ));
}

// ── Local identity service ───────────────────────────────────────────────────

#[tokio::test]
async fn the_local_identity_service_refuses_a_signature_with_crit() {
    let store = Arc::new(temp_store("crit-service"));
    let service = LocalIdentityService::new(store.clone(), KEY_ID.into(), BASE_URL.into());
    let payload = json!({"id": "0192f3c0-0000-7000-8000-000000000000", "status": "active"});
    let canonical = canonicalize(&payload).expect("payload canonicalises");

    let control = forge(&store, &plain(), &canonical);
    assert!(
        service
            .verify_signature(&control, &payload)
            .await
            .expect("verifies"),
        "control: the same signature without crit must verify"
    );
    let refused = forge(&store, &crit(), &canonical);
    assert!(
        !service
            .verify_signature(&refused, &payload)
            .await
            .expect("verifies"),
    );
}

// ── SD-JWT VC ────────────────────────────────────────────────────────────────

/// A credential issued the normal way, whose issuer-signed JWT is then re-signed
/// under `header` with its payload and disclosures untouched.
fn sd_jwt_vc_under(store: &KeyStore, vct: &str, header: &Value) -> String {
    let payload = json!({
        "id": "018f3a4c-0000-7000-8000-000000000001",
        "productGroup": "battery",
        "schemaVersion": "2.6.0",
        "batchId": "BATCH-7781",
    });
    let policy = ProductGroupAccessPolicy::for_passport("battery", "2.6.0")
        .expect("battery 2.6.0 schema is embedded");
    let issued = issue(
        store,
        KEY_ID,
        &payload,
        &policy,
        &Issuance {
            issuer: "https://passports.operator.example",
            vct,
            issued_at: 1_789_000_000,
            expires_at: Some(1_789_000_000 + 31_536_000),
            not_before: None,
            holder_key: None,
            status: None,
        },
    )
    .expect("issue");

    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let jwt_payload = b64
        .decode(issued.jwt().split('.').nth(1).expect("payload segment"))
        .expect("payload decodes");
    let mut header = header.clone();
    header["typ"] = json!(SD_JWT_VC_TYP);
    let jwt = forge(store, &header, &jwt_payload);
    SdJwt::new(jwt, issued.disclosures().to_vec()).serialise()
}

#[test]
fn an_sd_jwt_vc_with_crit_is_refused() {
    let store = temp_store("crit-sd-jwt-vc");
    let key = public_key(&store);
    let vct = vct_for(ProductGroup::Battery, "2.6.0");
    let now = Utc.timestamp_opt(1_789_000_060, 0).unwrap();

    assert!(
        verify(
            &sd_jwt_vc_under(&store, &vct, &plain()),
            &key,
            &vct,
            now,
            None,
            VerifyOptions::new(),
        )
        .is_ok(),
        "control: the same credential without crit must verify"
    );
    assert!(matches!(
        verify(
            &sd_jwt_vc_under(&store, &vct, &crit()),
            &key,
            &vct,
            now,
            None,
            VerifyOptions::new(),
        ),
        Err(SdJwtVcError::BadSignature)
    ));
}

// ── Ruleset bundle ───────────────────────────────────────────────────────────

/// The adapter a consumer writes: `verify_bundle` delegates the signature check
/// to the caller, and the natural implementation is this crate's verifier. It
/// verifies under the pinned algorithm and key. `verify_bundle` has already
/// compared the header's `alg` with the pin, and `verify_jws` makes its own
/// header check as well.
struct OverDppCrypto;

impl JwsVerify for OverDppCrypto {
    fn verify(&self, jws: &str, key: &PinnedKey<'_>) -> Result<bool, RulesetError> {
        // A pin naming an algorithm this crate does not implement is malformed
        // input, not evidence about the bundle: `Ok(false)` would report a
        // misconfigured pin as a forged bundle.
        let algorithm = KeyAlgorithm::from_jose_alg(key.alg).ok_or_else(|| {
            RulesetError::Malformed(format!("unsupported pinned algorithm `{}`", key.alg))
        })?;
        // A key that does not decode, or is not a point of that algorithm, is
        // malformed input; `verify_jws` distinguishes these errors from a bad
        // signature.
        let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(key.public_key_b64)
            .map_err(|e| RulesetError::Malformed(e.to_string()))?;
        let public_key = PublicKey::from_bytes(algorithm, &raw)
            .map_err(|e| RulesetError::Malformed(e.to_string()))?;
        match verify_jws(jws, &public_key) {
            Ok(()) => Ok(true),
            Err(JwsError::SignatureDoesNotVerify | JwsError::HeaderRefused(_)) => Ok(false),
            Err(error) => Err(RulesetError::Malformed(error.to_string())),
        }
    }
}

fn bundle(store: &KeyStore, header: &Value) -> SignedBundle {
    let content = json!({"rules": []});
    let manifest = RulesetManifest {
        bundle_version: "2026-Q3.1".to_owned(),
        effective_date: Utc.with_ymd_and_hms(2026, 7, 1, 0, 0, 0).unwrap(),
        act_citations: Vec::new(),
        schema_versions: BTreeMap::new(),
        content_sha256: content_hash(&content).expect("content hashes"),
    };
    SignedBundle {
        manifest_jws: forge(
            store,
            header,
            &serde_json::to_vec(&manifest).expect("manifest serialises"),
        ),
        content,
    }
}

#[test]
fn a_ruleset_bundle_whose_manifest_has_crit_is_refused() {
    let store = temp_store("crit-bundle");
    let key = public_key_b64(&store);
    let pin = PinnedKey {
        alg: "EdDSA",
        public_key_b64: &key,
    };
    let policy = AcceptancePolicy {
        now: Utc.with_ymd_and_hms(2026, 10, 5, 0, 0, 0).unwrap(),
        in_force: None,
    };

    assert!(
        verify_bundle(&bundle(&store, &plain()), &pin, &OverDppCrypto, &policy).is_ok(),
        "control: the same bundle without crit must verify"
    );
    assert!(matches!(
        verify_bundle(&bundle(&store, &crit()), &pin, &OverDppCrypto, &policy),
        Err(RulesetError::BadSignature)
    ));
}

/// The policy the pin tests read at: after the bundle's effective date, with
/// nothing in force.
fn bundle_policy() -> AcceptancePolicy<'static> {
    AcceptancePolicy {
        now: Utc.with_ymd_and_hms(2026, 10, 5, 0, 0, 0).unwrap(),
        in_force: None,
    }
}

/// The pin names the algorithm a bundle must verify under, and this crate verifies
/// only under the algorithms it implements. The bundle is Ed25519-signed under
/// `EdDSA`, so a pin naming another identifier is refused by `verify_bundle`
/// itself, as `BadSignature`, before the adapter runs. Only a header that names
/// the pin reaches the adapter, and an identifier this crate cannot verify under
/// is then refused as malformed: the pin is the caller's configuration.
#[test]
fn a_ruleset_bundle_is_refused_under_a_pin_for_another_algorithm() {
    let store = temp_store("pin-other-alg");
    let key = public_key_b64(&store);
    let signed = bundle(&store, &plain());

    assert!(
        verify_bundle(
            &signed,
            &PinnedKey {
                alg: "EdDSA",
                public_key_b64: &key,
            },
            &OverDppCrypto,
            &bundle_policy(),
        )
        .is_ok(),
        "control: the algorithm the bundle was signed under verifies"
    );
    for alg in ["ES256", "not-an-algorithm"] {
        assert!(
            matches!(
                verify_bundle(
                    &signed,
                    &PinnedKey {
                        alg,
                        public_key_b64: &key,
                    },
                    &OverDppCrypto,
                    &bundle_policy(),
                ),
                Err(RulesetError::BadSignature)
            ),
            "pinned under {alg}, header EdDSA"
        );
    }
    for alg in ["ES256", "not-an-algorithm"] {
        let named = bundle(&store, &json!({"alg": alg}));
        assert!(
            matches!(
                verify_bundle(
                    &named,
                    &PinnedKey {
                        alg,
                        public_key_b64: &key,
                    },
                    &OverDppCrypto,
                    &bundle_policy(),
                ),
                Err(RulesetError::Malformed(_))
            ),
            "pinned under {alg}, header {alg}"
        );
    }
}

/// The manifest's own header must name the pinned identifier, so `verify_bundle`
/// refuses a header that names another algorithm, `none` included, before the
/// adapter runs. The signature is genuine over the header it names, so the header's
/// `alg` is the only difference.
#[test]
fn a_ruleset_bundle_whose_header_names_another_algorithm_is_refused() {
    let store = temp_store("header-alg");
    let key = public_key_b64(&store);
    let pin = PinnedKey {
        alg: "EdDSA",
        public_key_b64: &key,
    };

    assert!(
        verify_bundle(
            &bundle(&store, &plain()),
            &pin,
            &OverDppCrypto,
            &bundle_policy()
        )
        .is_ok(),
        "control: a header naming the pinned algorithm verifies"
    );
    for header in [json!({"alg": "ES256"}), json!({"alg": "none"})] {
        assert!(
            matches!(
                verify_bundle(
                    &bundle(&store, &header),
                    &pin,
                    &OverDppCrypto,
                    &bundle_policy()
                ),
                Err(RulesetError::BadSignature)
            ),
            "header {header}"
        );
    }
}

/// `EdDSA` and `Ed25519` are separate JOSE registrations (RFC 9864 section 4.1),
/// and a bundle's header must name the pin's identifier exactly. So a bundle
/// pinned under one and headed with the other is refused by `verify_bundle`,
/// as `BadSignature`, before the adapter runs. The matching pairs verify.
#[test]
fn a_header_must_name_the_pins_identifier_exactly() {
    let store = temp_store("exact-identifier");
    let key = public_key_b64(&store);

    for alg in ["EdDSA", "Ed25519"] {
        assert!(
            verify_bundle(
                &bundle(&store, &json!({"alg": alg})),
                &PinnedKey {
                    alg,
                    public_key_b64: &key,
                },
                &OverDppCrypto,
                &bundle_policy(),
            )
            .is_ok(),
            "pin {alg}, header {alg}"
        );
    }
    for (pin_alg, header_alg) in [("EdDSA", "Ed25519"), ("Ed25519", "EdDSA")] {
        assert!(
            matches!(
                verify_bundle(
                    &bundle(&store, &json!({"alg": header_alg})),
                    &PinnedKey {
                        alg: pin_alg,
                        public_key_b64: &key,
                    },
                    &OverDppCrypto,
                    &bundle_policy(),
                ),
                Err(RulesetError::BadSignature)
            ),
            "pin {pin_alg}, header {header_alg}"
        );
    }
}
