//! The addresses this workspace gives its own things: the terms of its JSON-LD, its link
//! relations and its JSON Schemas.
//!
//! Each is a public name that lasts as long as the documents that use it, so all of them stand
//! at one permanent address. Two hosts were named here before that had never existed, in crates
//! that cannot see each other, and nothing noticed.

use std::collections::BTreeSet;
use std::path::Path;

use dpp_digital_link::Gs1LinkType;
use dpp_domain::{PassportCredential, PassportCredentialSubject};
use dpp_tests::fixtures::make_subject;
use dpp_vc::credential::{CredentialBuilder, CredentialRole};
use serde_json::Value;

/// Written out, so that a change of the constant fails here and is a decision.
const TERMS: &str = "https://w3id.org/odal-node/dpp#";
const SCHEMAS: &str = "https://w3id.org/odal-node/schema/";

#[test]
fn every_context_puts_our_terms_in_one_namespace() {
    let passport_credential = PassportCredential::new(
        "did:web:issuer.example.com".into(),
        PassportCredentialSubject {
            id: "urn:uuid:00000000-0000-0000-0000-000000000000".into(),
            payload_hash: "deadbeef".into(),
        },
    );
    let subject = make_subject(
        "did:web:holder.example.com",
        "Test Holder",
        CredentialRole::AuthorisedRepairer,
        vec!["battery".into()],
    );
    let access_credential =
        CredentialBuilder::new("did:web:issuer.example.com".into(), subject).build();

    assert_eq!(dpp_vocab::OWN_JSONLD_NAMESPACE, TERMS);
    let passport = dpp_vc::context_value();
    for (of, context) in [
        ("a passport", passport.as_array().expect("an array")),
        ("a passport's credential", &passport_credential.context),
        ("an access credential", &access_credential.context),
    ] {
        let prefixes: Vec<_> = context
            .iter()
            .filter_map(|entry| entry.get("dpp"))
            .collect();
        assert_eq!(prefixes, [TERMS], "{of}");
    }
}

/// `predecessor` and the other three are relations GS1 has no word for.
#[test]
fn our_own_link_relations_are_terms_of_that_namespace() {
    for (relation, name) in [
        (Gs1LinkType::Predecessor, "predecessor"),
        (Gs1LinkType::Successor, "successor"),
        (Gs1LinkType::HasComponent, "hasComponent"),
        (Gs1LinkType::IsComponentOf, "isComponentOf"),
    ] {
        assert_eq!(relation.as_gs1_uri(), format!("{TERMS}{name}"));
        assert_eq!(Gs1LinkType::parse(&format!("odal:{name}")), relation);
        // One name has one meaning: a passport has no term that is called the same.
        let context = dpp_vc::context_value();
        assert!(
            context[0].get(name).is_none(),
            "{name} is a term of a passport"
        );
    }
}

/// The address of a schema is made from where its file is, so a version that was copied from
/// the one before cannot keep that one's name.
#[test]
fn every_schema_is_named_by_its_place_and_version() {
    let mut named = BTreeSet::new();
    for dir in ["schemas", "document-schemas"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../dpp-domain")
            .join(dir);
        for family in std::fs::read_dir(&dir).expect("the schema directory") {
            let family = family.expect("an entry").path();
            for file in std::fs::read_dir(&family).expect("a family of schemas") {
                let file = file.expect("an entry").path();
                let text = std::fs::read_to_string(&file).expect("a schema");
                let schema: Value = serde_json::from_str(&text).expect("a schema is JSON");
                let name = family.file_name().and_then(|n| n.to_str()).expect("a name");
                let version = file
                    .file_stem()
                    .and_then(|v| v.to_str())
                    .and_then(|v| v.strip_prefix('v'))
                    .expect("v and a version");
                assert_eq!(schema["$id"], format!("{SCHEMAS}{name}/{version}"));
                assert!(named.insert(schema["$id"].to_string()), "{name} {version}");
            }
        }
    }
    assert!(named.len() >= 54, "only {} schemas were read", named.len());
}
