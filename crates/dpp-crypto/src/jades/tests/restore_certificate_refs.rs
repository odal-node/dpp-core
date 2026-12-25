//! What restoration refuses in the members that name the signer's certificate.

use serde_json::{Value, json};

use super::super::*;
use super::restore_refusals::restored_with;

#[test]
fn a_certificate_reference_that_is_present_must_also_hold_something() {
    let only = |header: &mut Value, name: &str, value: Value| {
        let object = header.as_object_mut().expect("object");
        for other in ["x5t#S256", "x5c", "sigX5ts", "x5t#o"] {
            object.remove(other);
        }
        // An `x5c` is not a reference by itself, so one under test sits beside a digest.
        if name == "x5c" {
            object.insert(
                "x5t#o".to_owned(),
                json!({"digAlg": "sha-512", "digVal": "AA"}),
            );
        }
        object.insert(name.to_owned(), value);
    };
    let digest = json!({"digAlg": "sha-512", "digVal": "AA"});
    for (case, name, value) in [
        ("an empty x5c", "x5c", json!([])),
        ("an x5c that is not an array", "x5c", json!("MAEB")),
        ("an x5c entry that is not base64", "x5c", json!(["***"])),
        ("an x5c entry that is empty", "x5c", json!([""])),
        ("an empty x5t#S256", "x5t#S256", json!("")),
        ("an x5t#S256 of the wrong length", "x5t#S256", json!("AAAA")),
        ("an x5t#S256 that is not a string", "x5t#S256", json!(7)),
        (
            "an x5t#o with no digest",
            "x5t#o",
            json!({"digAlg": "sha-512"}),
        ),
        (
            "an x5t#o with an extra member",
            "x5t#o",
            json!({"digAlg": "a", "digVal": "AA", "x": 1}),
        ),
        (
            "an x5t#o whose digest is not base64url",
            "x5t#o",
            json!({"digAlg": "sha-512", "digVal": "not base64url!"}),
        ),
        (
            "an x5t#o whose digest is empty",
            "x5t#o",
            json!({"digAlg": "sha-512", "digVal": ""}),
        ),
        (
            "a single sigX5ts reference",
            "sigX5ts",
            json!([digest.clone()]),
        ),
        ("a sigX5ts that is not an array", "sigX5ts", digest.clone()),
    ] {
        let result = restored_with(|header| only(header, name, value));
        assert!(
            matches!(result, Err(JadesRestoreError::InvalidCertificateReference)),
            "{case} must be refused"
        );
    }

    // The two halves of the form this crate builds must name the same certificate.
    let result = restored_with(|header| {
        header["x5c"] = json!(["MAEB"]);
        header["x5t#S256"] = json!("A".repeat(43));
    });
    assert!(matches!(
        result,
        Err(JadesRestoreError::InvalidCertificateReference)
    ));
}
