//! Emit JAdES-B-B, B-T, B-LT, and B-LTA artefacts for an external validator to judge.
//!
//! # Why this exists
//!
//! Every other test of the JAdES module checks our output against **our own
//! reading** of ETSI TS 119 182-1. That reading is careful and every clause is
//! cited, but it is still ours: a test built from a transcription agrees with
//! the transcription, including where the transcription is wrong.
//!
//! The European Commission publishes the reference implementation of AdES
//! creation and validation (DSS). Handing it an artefact and asking *"what is
//! this?"* is one of two checks here that are not circular, and the one that
//! judges a whole signature. The other holds the protected header to ETSI's own
//! JSON Schema, in `crates/dpp-tests/tests/jades_annex_b_schemas.rs`. This test
//! produces the artefact; `.github/oracle/jades/` runs the validator.
//!
//! # Why the certificates are self-signed, and why that is enough
//!
//! The question being asked is whether DSS recognises the generated baseline
//! levels, not whether these are qualified seals. The local self-signed TSA
//! produces verifiable RFC 3161 tokens so DSS can judge the format and level;
//! it does not establish trust in the test TSA or in the signing certificate.
//!
//! The signing certificate and TSA certificate are self-signed. DSS can still
//! determine the signature form and level and will correctly report the
//! certificates as untrusted. The oracle asserts the **form and level**, and
//! asserts nothing about trust.
//!
//! # Running
//!
//! ```text
//! EMIT_JADES_ARTIFACT=1 cargo test -p dpp-crypto --test jades_oracle_artifact
//! ```
//!
//! Requires OpenSSL for its local test TSA. Writes to `target/jades-oracle/`.
//! Without the variable the test still runs
//! and still checks the artefact is well-formed — it simply does not write it,
//! so an ordinary `just check` neither produces files nor skips the coverage.

use std::io;
use std::path::PathBuf;
use std::process::Command;

use base64::Engine;
use dpp_crypto::jades::{
    ArchiveTimestampAuthority, CertificateRef, EtsiUEncoding, JadesHeader, JadesLongTermEvidence,
    JadesValidationValues, TimestampAuthority, prepare,
};
use dpp_crypto::jws::verifier::verify_jws;
use dpp_crypto::keystore::KeyEntry;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::Value;

const B64URL: base64::engine::general_purpose::GeneralPurpose =
    base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// The PKCS#8 v1 prefix for an Ed25519 private key, per RFC 8410 clause 7.
///
/// Fixed: version 0, the `id-Ed25519` algorithm identifier (OID 1.3.101.112),
/// then the 32-byte seed inside an OCTET STRING inside an OCTET STRING. Used to
/// hand one key to two libraries — `ed25519-dalek` signs with it, `rcgen`
/// certifies it — so the certificate genuinely attests the key that signed.
///
/// The construction is checked rather than trusted: the test asserts the
/// certificate's embedded public key equals the signing key's own.
const PKCS8_ED25519_PREFIX: [u8; 16] = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
];

/// A local, self-signed RFC 3161 service used only to make the DSS artefact.
///
/// Its token proves that DSS recognises the B-T structure; it does not claim
/// that the test certificate is trusted or that the token has qualified status.
struct LocalTestAuthority {
    dir: PathBuf,
}

struct TemporaryKeyDirectory {
    dir: PathBuf,
}

impl TemporaryKeyDirectory {
    fn new(parent: &std::path::Path) -> Self {
        let dir = parent.join(format!("jades-test-ec-key-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).expect("creates a private-key temporary directory");
        Self { dir }
    }
}

impl Drop for TemporaryKeyDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl LocalTestAuthority {
    fn new() -> io::Result<Self> {
        let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        std::fs::create_dir_all(&target)?;
        let dir = target.join(format!("jades-test-tsa-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir)?;
        let authority = Self { dir };
        authority.create_certificate_and_config()?;
        Ok(authority)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn issue_token(&self, imprint_input: &[u8], data_file_name: &str) -> io::Result<Vec<u8>> {
        let data = self.path(data_file_name);
        let request = self.path("request.tsq");
        let response = self.path("response.tsr");
        let token = self.path("token.der");
        std::fs::write(&data, imprint_input)?;

        let mut command = Command::new("openssl");
        command
            .args(["ts", "-query", "-data"])
            .arg(&data)
            .args(["-sha256", "-cert", "-out"])
            .arg(&request);
        run_openssl("creating the RFC 3161 request", &mut command)?;

        let mut command = Command::new("openssl");
        command
            .args(["ts", "-reply", "-config"])
            .arg(self.path("tsa.cnf"))
            .arg("-queryfile")
            .arg(&request)
            .arg("-out")
            .arg(&response);
        run_openssl("issuing the RFC 3161 response", &mut command)?;

        let mut command = Command::new("openssl");
        command
            .args(["ts", "-verify", "-data"])
            .arg(&data)
            .arg("-in")
            .arg(&response)
            .arg("-CAfile")
            .arg(self.path("tsa.crt"));
        run_openssl("validating the RFC 3161 response", &mut command)?;

        let mut command = Command::new("openssl");
        command
            .args(["ts", "-reply", "-in"])
            .arg(&response)
            .arg("-token_out")
            .arg("-out")
            .arg(&token);
        run_openssl("extracting the RFC 3161 token", &mut command)?;

        std::fs::read(token)
    }

    fn create_certificate_and_config(&self) -> io::Result<()> {
        let certificate = self.path("tsa.crt");
        let key = self.path("tsa.key");
        let mut command = Command::new("openssl");
        command
            .args([
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-days",
                "1",
                "-subj",
                "/CN=JAdES local test TSA",
            ])
            .arg("-keyout")
            .arg(&key)
            .arg("-out")
            .arg(&certificate)
            .args(["-addext", "keyUsage=critical,digitalSignature"])
            .args(["-addext", "extendedKeyUsage=critical,timeStamping"]);
        run_openssl("creating the local test TSA certificate", &mut command)?;

        let serial = self.path("tsa.serial");
        std::fs::write(&serial, "01\n")?;
        // RFC 5816 updates RFC 3161 with ESSCertIDv2; use SHA-256 for the TSA
        // certificate identifier as well as for the time-stamp message imprint.
        let config = format!(
            "[ tsa ]\n\
             default_tsa = tsa_config1\n\
             [ tsa_config1 ]\n\
             serial = {}\n\
             signer_cert = {}\n\
             signer_key = {}\n\
             signer_digest = sha256\n\
             default_policy = 1.2.3.4.1\n\
             digests = sha256\n\
             accuracy = secs:1\n\
             ordering = yes\n\
             tsa_name = yes\n\
             ess_cert_id_chain = no\n\
             ess_cert_id_alg = sha256\n",
            serial.display(),
            certificate.display(),
            key.display(),
        );
        std::fs::write(self.path("tsa.cnf"), config)
    }
}

impl TimestampAuthority for LocalTestAuthority {
    type Error = io::Error;

    fn timestamp(&self, signature_value_base64url: &[u8]) -> Result<Vec<u8>, Self::Error> {
        self.issue_token(signature_value_base64url, "signature-value.txt")
    }
}

impl ArchiveTimestampAuthority for LocalTestAuthority {
    type Error = io::Error;

    fn timestamp_archive(&self, archive_imprint_input: &[u8]) -> Result<Vec<u8>, Self::Error> {
        self.issue_token(archive_imprint_input, "archive-imprint.txt")
    }
}

impl Drop for LocalTestAuthority {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn run_openssl(label: &str, command: &mut Command) -> io::Result<()> {
    let output = command.output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "{label}: {}",
            String::from_utf8_lossy(&output.stderr)
        )))
    }
}

fn pkcs8_der(signing_key: &SigningKey) -> Vec<u8> {
    let mut der = Vec::with_capacity(48);
    der.extend_from_slice(&PKCS8_ED25519_PREFIX);
    der.extend_from_slice(&signing_key.to_bytes());
    der
}

fn der_tlv(tag: u8, value: &[u8]) -> Vec<u8> {
    let mut der = vec![tag];
    if value.len() < 128 {
        der.push(value.len() as u8);
    } else {
        let length = value.len().to_be_bytes();
        let first = length
            .iter()
            .position(|byte| *byte != 0)
            .expect("non-empty DER values have a non-zero length");
        let length = &length[first..];
        der.push(0x80 | length.len() as u8);
        der.extend_from_slice(length);
    }
    der.extend_from_slice(value);
    der
}

/// Build PKCS#8 from the EC JWK coordinates so OpenSSL can issue a certificate
/// for the exact key that `KeyEntry` will use to sign the oracle artefact.
fn ec_pkcs8_der(jwk: &Value) -> Vec<u8> {
    const EC_PUBLIC_KEY_OID: [u8; 7] = [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
    let curve_oid: &[u8] = match jwk["crv"].as_str().expect("curve name") {
        "P-256" => &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07],
        "P-384" => &[0x2b, 0x81, 0x04, 0x00, 0x22],
        "P-521" => &[0x2b, 0x81, 0x04, 0x00, 0x23],
        curve => panic!("unsupported fixture curve {curve}"),
    };
    let private = B64URL
        .decode(jwk["d"].as_str().expect("private scalar"))
        .expect("private scalar is base64url");
    let x = B64URL
        .decode(jwk["x"].as_str().expect("x coordinate"))
        .expect("x coordinate is base64url");
    let y = B64URL
        .decode(jwk["y"].as_str().expect("y coordinate"))
        .expect("y coordinate is base64url");

    let mut public_point = vec![0x04];
    public_point.extend_from_slice(&x);
    public_point.extend_from_slice(&y);

    let mut ec_private = der_tlv(0x02, &[1]);
    ec_private.extend_from_slice(&der_tlv(0x04, &private));
    ec_private.extend_from_slice(&der_tlv(0xa0, &der_tlv(0x06, curve_oid)));
    let mut public_bit_string = vec![0];
    public_bit_string.extend_from_slice(&public_point);
    ec_private.extend_from_slice(&der_tlv(0xa1, &der_tlv(0x03, &public_bit_string)));
    let ec_private = der_tlv(0x30, &ec_private);

    let mut algorithm = der_tlv(0x06, &EC_PUBLIC_KEY_OID);
    algorithm.extend_from_slice(&der_tlv(0x06, curve_oid));
    let algorithm = der_tlv(0x30, &algorithm);

    let mut private_key_info = der_tlv(0x02, &[0]);
    private_key_info.extend_from_slice(&algorithm);
    private_key_info.extend_from_slice(&der_tlv(0x04, &ec_private));
    der_tlv(0x30, &private_key_info)
}

fn create_ec_certificate(dir: &std::path::Path, name: &str, jwk: &Value) -> Vec<u8> {
    let temporary = TemporaryKeyDirectory::new(dir.parent().expect("target has a parent"));
    let key_der = temporary.dir.join(format!("{name}.key.der"));
    let key_pem = temporary.dir.join(format!("{name}.key.pem"));
    let certificate = temporary.dir.join(format!("{name}.certificate.der"));
    std::fs::write(&key_der, ec_pkcs8_der(jwk)).expect("writes the EC PKCS#8 key");

    let mut command = Command::new("openssl");
    command
        .args(["pkey", "-inform", "DER", "-in"])
        .arg(&key_der)
        .arg("-out")
        .arg(&key_pem);
    run_openssl("decoding the EC test key", &mut command).expect("OpenSSL reads EC PKCS#8");

    let mut command = Command::new("openssl");
    command
        .args(["req", "-new", "-x509", "-key"])
        .arg(&key_pem)
        .args(["-days", "1", "-subj", "/CN=JAdES ECDSA oracle test"])
        .arg("-outform")
        .arg("DER")
        .arg("-out")
        .arg(&certificate);
    run_openssl("issuing the ECDSA test certificate", &mut command)
        .expect("OpenSSL issues a matching EC certificate");
    std::fs::read(certificate).expect("reads the ECDSA test certificate")
}

/// The payload an artefact carries: a passport-shaped document, so the oracle
/// judges something the same shape as the real thing.
fn payload() -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "passportId": "01937f4e-0000-7000-8000-000000000001",
        "productGroup": "battery",
        "schemaVersion": "2.6.0",
        "gtin": "09506000134352",
        "status": "published",
    }))
    .expect("payload serialises")
}

#[test]
fn emit_and_self_check_a_jades_artifact() {
    // One Ed25519 key, used twice: dalek signs the JWS, rcgen certifies the
    // same key. A certificate over a different key would make the artefact
    // structurally valid and semantically a lie.
    // `dpp-crypto`'s internal `os_rng()` is crate-private, so an integration
    // test reaches for the same underlying source directly.
    let mut rng = rand::rand_core::UnwrapErr(rand::rngs::SysRng);
    let signing_key = SigningKey::generate(&mut rng);
    let key_pair = rcgen::KeyPair::try_from(pkcs8_der(&signing_key).as_slice())
        .expect("rcgen accepts the PKCS#8 encoding");

    let mut params = rcgen::CertificateParams::new(vec!["jades-oracle.test.invalid".to_owned()])
        .expect("subject alt name is valid");
    params
        .distinguished_name
        .push(rcgen::DnType::CommonName, "Odal Node JAdES oracle (test)");
    params
        .distinguished_name
        .push(rcgen::DnType::OrganizationName, "Odal Node");
    let certificate = params
        .self_signed(&key_pair)
        .expect("a self-signed certificate is issuable");
    let cert_der = certificate.der().to_vec();

    // The construction above is a hand-built PKCS#8. Prove the two libraries
    // ended up on the same key rather than assuming it.
    let cert_spki = x509_public_key(&cert_der);
    assert_eq!(
        cert_spki,
        signing_key.verifying_key().to_bytes(),
        "the certificate must attest the key that signs, or the artefact is a lie"
    );

    // Build and sign.
    let header = JadesHeader {
        alg: "EdDSA".into(),
        iat: chrono::Utc::now().timestamp(),
        certificate: CertificateRef::chain_of_der(std::slice::from_ref(&cert_der))
            .expect("a one-certificate chain"),
        content_type: Some("json".into()),
    };
    let body = payload();
    let prepared = prepare(&header, &body).expect("prepares");
    let signature = signing_key.sign(prepared.signing_input());
    let signature_bytes = signature.to_bytes();
    let compact = prepared
        .assemble(&signature_bytes)
        .expect("assembles")
        .into_string();

    // Self-check before handing it to anyone: three segments, the payload comes
    // back unchanged, and the signature verifies against the certified key.
    let parts: Vec<&str> = compact.split('.').collect();
    assert_eq!(parts.len(), 3);
    assert_eq!(B64URL.decode(parts[1]).expect("payload b64"), body);
    {
        use ed25519_dalek::Verifier;
        let sig: [u8; 64] = B64URL
            .decode(parts[2])
            .expect("signature b64")
            .try_into()
            .expect("64 bytes");
        signing_key
            .verifying_key()
            .verify(
                format!("{}.{}", parts[0], parts[1]).as_bytes(),
                &ed25519_dalek::Signature::from_bytes(&sig),
            )
            .expect("the emitted artefact verifies as a plain JWS");
    }

    if std::env::var("EMIT_JADES_ARTIFACT").is_err() {
        return;
    }

    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/jades-oracle")
        .canonicalize()
        .unwrap_or_else(|_| {
            let p =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/jades-oracle");
            std::fs::create_dir_all(&p).expect("artefact directory is writable");
            p
        });
    std::fs::create_dir_all(&dir).expect("artefact directory is writable");
    let authority = LocalTestAuthority::new().expect("the local RFC 3161 test TSA starts");

    for (algorithm, name, fixture) in [
        (
            "ES256",
            "es256",
            include_str!("../src/jws/fixtures/w3c-vc-jose-cose/vm-p256.json"),
        ),
        (
            "ES384",
            "es384",
            include_str!("../src/jws/fixtures/w3c-vc-jose-cose/vm-p384.json"),
        ),
        (
            "ES512",
            "es512",
            include_str!("../src/jws/fixtures/w3c-vc-jose-cose/vm-p521.json"),
        ),
    ] {
        let fixture: Value = serde_json::from_str(fixture).expect("W3C fixture is JSON");
        let jwk = &fixture["secretKeyJwk"];
        let key = KeyEntry::from_private_jwk(jwk).expect("W3C private JWK is a valid key");
        assert_eq!(key.algorithm().jose_alg(), algorithm);

        let ec_certificate = create_ec_certificate(&dir, name, jwk);
        assert_eq!(
            x509_public_key(&ec_certificate),
            key.public_key().as_bytes(),
            "the {algorithm} certificate must attest the key that signs"
        );

        let header = JadesHeader {
            alg: algorithm.to_owned(),
            iat: chrono::Utc::now().timestamp(),
            certificate: CertificateRef::chain_of_der(std::slice::from_ref(&ec_certificate))
                .expect("a one-certificate chain"),
            content_type: Some("json".into()),
        };
        let prepared = prepare(&header, &body).expect("prepares ECDSA JAdES-B-B");
        let signature = key
            .sign(prepared.signing_input())
            .expect("the matching ECDSA key signs");
        let artifact = prepared.assemble(&signature).expect("assembles");
        assert!(
            verify_jws(artifact.as_str(), &key.public_key()).is_ok(),
            "the {algorithm} JAdES signature verifies before DSS sees it"
        );
        std::fs::write(dir.join(format!("signature-{name}.jws")), artifact.as_str())
            .expect("writes the {algorithm} DSS artefact");
        std::fs::write(dir.join(format!("certificate-{name}.der")), &ec_certificate)
            .expect("writes the {algorithm} certificate");

        let timestamped = prepared
            .clone()
            .assemble_with_timestamp_with_encoding(&signature, &authority, EtsiUEncoding::Base64Url)
            .expect("the local test TSA timestamps the {algorithm} signature");
        std::fs::write(
            dir.join(format!("signature-{name}-b-t.jws")),
            timestamped.as_str(),
        )
        .expect("writes the {algorithm} B-T artefact");

        let long_term = timestamped
            .add_long_term_evidence(JadesLongTermEvidence {
                signature: JadesValidationValues {
                    certificates: vec![ec_certificate],
                    ..JadesValidationValues::default()
                },
                signature_timestamp: JadesValidationValues::default(),
            })
            .expect("adds the ECDSA signer certificate as B-LT validation data");
        std::fs::write(
            dir.join(format!("signature-{name}-b-lt.jws")),
            long_term.as_str(),
        )
        .expect("writes the ECDSA B-LT artefact");
        let archived = long_term
            .add_archive_timestamp(&authority)
            .expect("adds an ECDSA B-LTA archive timestamp");
        std::fs::write(
            dir.join(format!("signature-{name}-b-lta.jws")),
            archived.as_str(),
        )
        .expect("writes the ECDSA B-LTA artefact");

        if name == "es256" {
            let mut corrupted_archive: Value =
                serde_json::from_str(archived.as_str()).expect("ES256 B-LTA JSON");
            let encoded_component = corrupted_archive["header"]["etsiU"][1]
                .as_str()
                .expect("Base64url xVals component");
            let mut component: Value = serde_json::from_slice(
                &B64URL
                    .decode(encoded_component)
                    .expect("valid component Base64url"),
            )
            .expect("xVals component JSON");
            component["xVals"][0]["x509Cert"]["val"] = Value::String(
                base64::engine::general_purpose::STANDARD.encode(b"tampered certificate value"),
            );
            corrupted_archive["header"]["etsiU"][1] = Value::String(B64URL.encode(
                serde_json::to_vec(&component).expect("serializes mutated xVals component"),
            ));
            std::fs::write(
                dir.join("signature-es256-invalid-archive-imprint.jws"),
                serde_json::to_string(&corrupted_archive).expect("corrupted B-LTA JSON"),
            )
            .expect("writes the archive-imprint mutation");
        }
    }

    std::fs::write(dir.join("signature-b-b.jws"), &compact)
        .expect("writes the JAdES-B-B signature");
    let jades_b_t = prepared
        .assemble_with_timestamp(&signature_bytes, &authority)
        .expect("the local test TSA issues and validates an RFC 3161 token");
    std::fs::write(dir.join("signature.jws"), jades_b_t.as_str())
        .expect("writes the JAdES-B-T signature");

    let mut corrupted_timestamp: Value =
        serde_json::from_str(jades_b_t.as_str()).expect("JAdES-B-T JSON");
    let encoded_component = corrupted_timestamp["header"]["etsiU"][0]
        .as_str()
        .expect("Base64url sigTst component");
    let mut component: Value = serde_json::from_slice(
        &B64URL
            .decode(encoded_component)
            .expect("valid sigTst Base64url"),
    )
    .expect("sigTst component JSON");
    let timestamp_value = &mut component["sigTst"]["tstTokens"][0]["val"];
    let mut timestamp_der = base64::engine::general_purpose::STANDARD
        .decode(timestamp_value.as_str().expect("timestamp token is base64"))
        .expect("timestamp token is base64");
    *timestamp_der
        .last_mut()
        .expect("timestamp token is non-empty") ^= 1;
    *timestamp_value =
        Value::String(base64::engine::general_purpose::STANDARD.encode(timestamp_der));
    corrupted_timestamp["header"]["etsiU"][0] = Value::String(
        B64URL.encode(serde_json::to_vec(&component).expect("serializes mutated sigTst component")),
    );
    std::fs::write(
        dir.join("signature-invalid-timestamp.jws"),
        serde_json::to_string(&corrupted_timestamp).expect("corrupted timestamp JSON"),
    )
    .expect("writes the invalid timestamp mutation");

    let jades_b_lt = jades_b_t
        .clone()
        .add_long_term_evidence(JadesLongTermEvidence {
            signature: JadesValidationValues {
                certificates: vec![cert_der.clone()],
                ..JadesValidationValues::default()
            },
            signature_timestamp: JadesValidationValues::default(),
        })
        .expect("adds the signer certificate as B-LT validation data");
    std::fs::write(dir.join("signature-b-lt.jws"), jades_b_lt.as_str())
        .expect("writes the JAdES-B-LT signature");

    let jades_b_lta = jades_b_lt
        .add_archive_timestamp(&authority)
        .expect("adds and validates the RFC 3161 archive time-stamp");
    std::fs::write(dir.join("signature-b-lta.jws"), jades_b_lta.as_str())
        .expect("writes the JAdES-B-LTA signature");

    let renewed = jades_b_lta
        .renew_archive_timestamp_with_validation(
            JadesValidationValues {
                certificates: vec![cert_der.clone()],
                ..JadesValidationValues::default()
            },
            JadesValidationValues {
                certificates: vec![cert_der.clone()],
                ..JadesValidationValues::default()
            },
            &authority,
        )
        .expect("adds a renewed archive timestamp with anyValData and tstVD");
    std::fs::write(dir.join("signature-b-lta-renewed.jws"), renewed.as_str())
        .expect("writes the renewed JAdES-B-LTA signature");

    let mut mutated: Value = serde_json::from_str(renewed.as_str()).expect("renewed JWS JSON");
    let components = mutated["header"]["etsiU"]
        .as_array_mut()
        .expect("renewed etsiU components");
    let any_val_index = (0..components.len())
        .find(|&index| {
            let Some(encoded) = components[index].as_str() else {
                return false;
            };
            let Ok(decoded) = B64URL.decode(encoded) else {
                return false;
            };
            serde_json::from_slice::<Value>(&decoded)
                .is_ok_and(|component| component.get("anyValData").is_some())
        })
        .expect("renewal emits anyValData");
    let encoded = components[any_val_index]
        .as_str()
        .expect("Base64url anyValData component");
    let mut component: Value = serde_json::from_slice(
        &B64URL
            .decode(encoded)
            .expect("anyValData component is Base64url"),
    )
    .expect("anyValData component JSON");
    component["anyValData"]["xVals"][0]["x509Cert"]["val"] = Value::String(
        base64::engine::general_purpose::STANDARD.encode(b"tampered renewal evidence"),
    );
    components[any_val_index] = Value::String(
        B64URL.encode(serde_json::to_vec(&component).expect("serializes mutated anyValData")),
    );
    std::fs::write(
        dir.join("signature-b-lta-renewed-invalid-imprint.jws"),
        serde_json::to_string(&mutated).expect("mutated renewed JWS JSON"),
    )
    .expect("writes the renewal-imprint mutation");

    // The same chain under clear-JSON incorporation (clause 5.3.1): the components stay JSON
    // objects. DSS judges B-T and B-LT here, because a signature time-stamp covers the
    // signature value and not the components. It cannot judge a clear-JSON *archive*
    // time-stamp: DSS 6.5.2's imprint builder logs "Canonicalization is not supported in the
    // current version" and serializes each component with its own JSON writer, so such an
    // `arcTst` reads as HASH_FAILURE whatever this crate hashed. That input (clause
    // 5.3.6.2.4, RFC 8785) is covered by unit tests alone, and is not claimed.
    let clear_b_t = prepared
        .assemble_with_timestamp_with_encoding(
            &signature_bytes,
            &authority,
            EtsiUEncoding::ClearJson,
        )
        .expect("the local test TSA timestamps the clear-JSON signature");
    std::fs::write(dir.join("signature-clear-json-b-t.jws"), clear_b_t.as_str())
        .expect("writes the clear-JSON B-T signature");
    let clear_b_lt = clear_b_t
        .add_long_term_evidence(JadesLongTermEvidence {
            signature: JadesValidationValues {
                certificates: vec![cert_der.clone()],
                ..JadesValidationValues::default()
            },
            signature_timestamp: JadesValidationValues::default(),
        })
        .expect("adds the signer certificate as clear-JSON B-LT validation data");
    std::fs::write(
        dir.join("signature-clear-json-b-lt.jws"),
        clear_b_lt.as_str(),
    )
    .expect("writes the clear-JSON B-LT signature");

    std::fs::write(dir.join("certificate.der"), &cert_der).expect("writes the certificate");
    println!("wrote JAdES artefacts to {}", dir.display());
}

/// Pull the public key bytes out of a DER certificate's SubjectPublicKeyInfo.
///
/// Uses `x509-parser`, which `rcgen` already brings in, rather than
/// index-arithmetic on DER — the point of this helper is to *check* the
/// hand-built PKCS#8, and checking it with another hand-rolled parser would
/// prove nothing.
fn x509_public_key(der: &[u8]) -> Vec<u8> {
    use x509_parser::prelude::*;
    let (_, cert) = X509Certificate::from_der(der).expect("certificate parses");
    cert.public_key().subject_public_key.data.as_ref().to_vec()
}
