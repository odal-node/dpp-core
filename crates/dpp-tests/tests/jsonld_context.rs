//! The JSON-LD context references only remote contexts that resolve.
//!
//! A string entry in an `@context` array is fetched by the consumer at
//! expansion time. One that 404s fails a conforming processor outright and
//! makes a lenient one drop every term it cannot define — and since passport
//! payloads use bare keys, that leaves the `ld+json` door conveying no linked
//! data at all. Two such entries existed simultaneously before this: one in
//! this crate, one hand-rolled in the resolver, each pointing at a different
//! dead URL.

use dpp_domain::{
    FacilitySnapshot, Gtin, Passport, PassportCredential, PassportHeader, ProductIdentifier,
};
use dpp_tests::fixtures::make_subject;
use dpp_vc::credential::{CredentialBuilder, CredentialRole, DppCredentialSubject};
use dpp_vc::{REMOTE_CONTEXTS, context_value, frame_passport, passport_context, strip_context};
use serde_json::{Value, json};

#[path = "jsonld_support/projected_battery.rs"]
mod projected_battery;

/// Remote contexts confirmed to resolve, with the date checked.
///
/// Deliberately a hardcoded list rather than a live fetch: the main gate must
/// not depend on the network. The value is that adding a remote context means
/// editing this list, which is the moment someone checks the URL.
///
/// Workspace-wide, not just `dpp_vc::jsonld`: every `@context` array the
/// workspace can emit is checked against this same list, in
/// `every_context_array_the_workspace_can_emit_is_verified_resolvable` below.
const VERIFIED_RESOLVABLE: &[(&str, &str)] = &[
    ("https://www.w3.org/ns/did/v1", "2026-07-30"),
    ("https://www.w3.org/ns/credentials/v2", "2026-08-07"),
];

/// Fail on any string `@context` entry not in [`VERIFIED_RESOLVABLE`]. Object
/// entries (inline term maps) carry no fetch obligation and are skipped.
fn assert_verified_resolvable(label: &str, entries: &[Value]) {
    for entry in entries {
        let Value::String(url) = entry else {
            continue;
        };
        assert!(
            VERIFIED_RESOLVABLE.iter().any(|(known, _)| known == url),
            "{label}: '{url}' is referenced as a remote context but is not in \
             VERIFIED_RESOLVABLE. Confirm it resolves, add it with the date \
             checked, or inline the terms instead."
        );
    }
}

/// Every string entry in the context is one somebody has confirmed resolves.
#[test]
fn every_remote_context_is_verified_resolvable() {
    let ctx = context_value();
    let entries = ctx.as_array().expect("@context is an array");
    assert_verified_resolvable("dpp_vc::jsonld::passport_context", entries);
}

/// Every `@context` array anything in the workspace can emit — not just the
/// passport envelope — references only verified-resolvable remote contexts.
///
/// Both `PassportCredential` and `DppAccessCredential` hard-code their own
/// `@context` array, so neither was covered by the passport-envelope-only
/// check above, which is why each independently grew a dead
/// `schema.odal-node.io` entry. This is the guard that stops a third type
/// from doing the same.
#[test]
fn every_context_array_the_workspace_can_emit_is_verified_resolvable() {
    let passport_credential = PassportCredential::new(
        "did:web:issuer.example.com".into(),
        dpp_domain::PassportCredentialSubject {
            id: "urn:uuid:00000000-0000-0000-0000-000000000000".into(),
            payload_hash: "deadbeef".into(),
        },
    );
    assert_verified_resolvable("PassportCredential", &passport_credential.context);

    let access_credential = CredentialBuilder::new(
        "did:web:authority.example.com".into(),
        DppCredentialSubject {
            id: "did:web:holder.example.com".into(),
            name: "Test Holder".into(),
            role: CredentialRole::AuthorisedRepairer,
            country: "DE".into(),
            product_groups: vec!["textile".into()],
            product_categories: vec![],
            passports: vec![],
        },
    )
    .build();
    assert_verified_resolvable("DppAccessCredential", &access_credential.context);
}

/// The declared list and what is actually emitted cannot drift apart.
#[test]
fn the_declared_remote_context_list_matches_what_is_emitted() {
    let ctx = context_value();
    let emitted: Vec<&str> = ctx
        .as_array()
        .expect("array")
        .iter()
        .filter_map(Value::as_str)
        .collect();

    assert_eq!(
        emitted, REMOTE_CONTEXTS,
        "REMOTE_CONTEXTS disagrees with the context actually built"
    );
}

/// The vocabulary is inlined, so the document defines its own terms.
///
/// Hosting a context document is a commitment to keep a URL alive for as long
/// as any passport references it. Inlining removes that obligation entirely and
/// cannot 404.
#[test]
fn the_passport_vocabulary_is_inlined() {
    let ctx = context_value();
    let inline = ctx
        .as_array()
        .expect("array")
        .iter()
        .find(|e| e.is_object())
        .expect("the context carries an inline term map");

    // `id`, not `passportId`. The term used to be `passportId`, and this loop
    // asserted it was present for as long as it existed — while the key the
    // passport actually emits is `id`, which had no term of its own at all.
    for term in ["dpp", "productIdentifier", "productGroup", "id"] {
        assert!(
            inline.get(term).is_some(),
            "term '{term}' is not defined inline — a consumer would have to \
             fetch it from somewhere"
        );
    }

    // 🚨 `gtin` is inline too, but **scoped to `productIdentifier`**, which is
    // where the key now is. This loop used to look for it at the top level,
    // and that is precisely the assertion that kept passing while the
    // credential stopped carrying the identifier at all: a term is reachable
    // only at the position its key occupies.
    assert!(
        inline["productIdentifier"]["@context"]
            .get("gtin")
            .is_some(),
        "the GS1 term must be defined where the key is"
    );
}

/// No dead URL from any previous definition comes back, in any context array.
#[test]
fn the_withdrawn_context_urls_stay_out() {
    let passport_credential = PassportCredential::new(
        "did:web:issuer.example.com".into(),
        dpp_domain::PassportCredentialSubject {
            id: "urn:uuid:00000000-0000-0000-0000-000000000000".into(),
            payload_hash: "deadbeef".into(),
        },
    );
    let access_credential = CredentialBuilder::new(
        "did:web:authority.example.com".into(),
        DppCredentialSubject {
            id: "did:web:holder.example.com".into(),
            name: "Test Holder".into(),
            role: CredentialRole::AuthorisedRepairer,
            country: "DE".into(),
            product_groups: vec!["textile".into()],
            product_categories: vec![],
            passports: vec![],
        },
    )
    .build();

    let serialised = [
        serde_json::to_string(&passport_context()).expect("serialises"),
        serde_json::to_string(&passport_credential.context).expect("serialises"),
        serde_json::to_string(&access_credential.context).expect("serialises"),
    ]
    .join("\n");

    for dead in [
        "https://odal-node.io/schemas/dpp/v1",
        "https://ref.gs1.org/standards/digital-link/context/",
        "https://schema.odal-node.io/credentials/dpp-passport/v1",
        "https://schema.odal-node.io/credentials/dpp-access/v1",
    ] {
        assert!(
            !serialised.contains(dead),
            "'{dead}' does not resolve — no DNS record — and must not be \
             referenced as a remote context"
        );
    }
}

/// Every prefix this context declares is either our own namespace or a
/// vocabulary `dpp-vocab` records as verified — the same rule `dpp-aas`
/// enforces for `semanticId`, extended to the JSON-LD door.
///
/// `gs1:` and `schema:` were both declared here with no provenance record, and
/// both were removed in favour of `dpp:`-only terms. `gs1:` has since come back
/// — GS1's `gtin` definition was read on 2026-08-11 and the vocabulary is
/// `verified` in `dpp-vocab` — and it came back *through* this gate rather than
/// around it, which is the case the gate was written for. `schema:` is still
/// refused: Schema.org is `tracked`, evaluated and not adopted.
///
/// A term that maps to another declared prefix (e.g. `"gtin": "gs1:gtin"`) is
/// not itself a namespace declaration and is skipped — only entries whose value
/// is an absolute IRI declare one.
#[test]
fn every_declared_prefix_is_ours_or_verified() {
    // This crate's own JSON-LD vocabulary — a dereferenceable-shaped IRI by
    // JSON-LD convention, distinct from `dpp_vocab::OWN_NAMESPACE`
    // (`urn:odal-node:`), which is `dpp-aas`'s `semanticId` scheme. Two
    // conventions for one project, each right for its own door.
    const OWN_JSONLD_NAMESPACE: &str = "https://schema.odal-node.io/dpp#";

    let ctx = context_value();
    let inline = ctx
        .as_array()
        .expect("array")
        .iter()
        .find(|e| e.is_object())
        .expect("the context carries an inline term map")
        .as_object()
        .expect("the inline entry is an object");

    let register = dpp_vocab::VocabularyRegister::new();
    let mut checked = 0usize;
    for (term, value) in inline {
        let Some(iri) = value.as_str() else { continue };
        if !iri.contains("://") {
            continue; // a compact-IRI term alias, not a prefix declaration
        }
        checked += 1;
        let verdict = register.verdict(iri);
        assert!(
            iri.starts_with(OWN_JSONLD_NAMESPACE) || verdict.is_permitted(),
            "term '{term}' declares prefix '{iri}', which is neither our own \
             namespace nor a verified vocabulary: {}",
            verdict.reason()
        );
    }
    assert!(
        checked > 0,
        "the gate asserted nothing — no prefix declarations found"
    );
}

/// Framing keeps the payload intact and stripping is its inverse.
#[test]
fn framing_round_trips_a_passport() {
    let passport = json!({ "id": "urn:dpp:abc", "productName": "EcoCell" });
    let framed = frame_passport(passport.clone());

    assert!(framed.get("@context").is_some(), "framing adds the context");
    assert_eq!(framed["productName"], "EcoCell");
    assert_eq!(strip_context(framed), passport);
}

/// 🚨 Every key a product identifier carries has a term, at the position it
/// occupies.
///
/// A JSON-LD term is only reachable where the key actually is. When the
/// identifier moved from a bare `gtin` at the top of `productGroupData` to a
/// `productIdentifier` object, the `gs1:gtin` term stayed behind and
/// `productIdentifier` had no definition — so expansion dropped the node and
/// everything inside it. Measured against a processor before the fix: the old
/// shape expanded `productGroupData` to `{"https://ref.gs1.org/voc/gtin": …}`,
/// the current one to `{}`. A credential whose semantic form carried no
/// product identity at all, and nothing said so.
///
/// This asserts the terms rather than running an expansion, because the
/// workspace has no JSON-LD processor — so it catches the drift that caused
/// the defect without claiming to verify expansion. Two things are checked,
/// because either alone lets the defect back: that every key the wire form
/// actually carries has a term, and that each term names the IRI it should.
/// A term aimed at the wrong IRI is as wrong as no term and is just as quiet.
///
/// 🚨 The key set is read off the serialised variants, never listed here. A
/// literal list is the same mistake one level up — an assertion pinned to the
/// keys that existed when it was written, which is precisely how the old
/// top-level `gtin` check went on passing after the key moved.
#[test]
fn every_product_identifier_key_has_a_scoped_term() {
    let ctx = context_value();
    let terms = ctx
        .as_array()
        .expect("@context is an array")
        .iter()
        .find(|e| e.is_object())
        .and_then(Value::as_object)
        .expect("the context carries an inline term map");

    let scoped = terms["productIdentifier"]["@context"]
        .as_object()
        .expect("productIdentifier defines a scoped context, or its node is dropped");

    // 🚨 The keys are read off the serialised variants rather than listed
    // here. A literal list would be one more assertion pinned to a position:
    // a fourth clause 5 scheme would add a key, the list would not know, and
    // the new key would be dropped on expansion exactly as `gtin` was.
    for identifier in [
        ProductIdentifier::gs1(Gtin::parse("09506000134352").expect("valid GTIN literal")),
        ProductIdentifier::identification_link("https://example.com/p/1")
            .expect("valid identification link"),
        ProductIdentifier::did("did:web:example.com:p:1").expect("valid DID"),
    ] {
        let wire = serde_json::to_value(&identifier).expect("a product identifier serialises");
        for key in wire.as_object().expect("a tagged object").keys() {
            assert!(
                scoped.contains_key(key),
                "`{key}` appears inside productIdentifier and has no term: {scoped:?}"
            );
        }
    }

    // Presence alone is not enough: a term aimed at the wrong IRI passes every
    // check above and still says something false about the identifier.
    for (key, iri) in [
        ("scheme", "dpp:identifierScheme"),
        ("gtin", "gs1:gtin"),
        ("url", "dpp:identificationLink"),
        ("did", "dpp:decentralizedIdentifier"),
    ] {
        assert_eq!(scoped[key], json!(iri), "`{key}` maps to the wrong IRI");
    }

    // 🚨 And they must stay scoped. `scheme` is also a facility-snapshot field,
    // so a global term would file a GLN scheme under the product identifier's
    // meaning — two different things collapsed into one IRI.
    for key in ["scheme", "url", "did"] {
        assert!(
            !terms.contains_key(key),
            "`{key}` must not be a global term; it means different things elsewhere"
        );
    }

    // Scoped contexts are a JSON-LD 1.1 feature; without the version marker a
    // processor treats the inner `@context` as an error rather than a scope.
    assert_eq!(terms["@version"], json!(1.1));
}

/// 🚨 Every key a `Passport` emits has a term, and every term names a key it
/// emits.
///
/// A JSON-LD term is reachable only at the position its key occupies. A key
/// with no term is dropped on expansion, taking everything inside it; a term
/// whose key does not exist is inert and silently claims to define something.
/// Both had happened, in the same object, and nothing compared the two sides:
/// six of thirty-seven keys carried a term, `passportId` pointed at a key
/// called `id`, and `jws` pointed at keys called `jwsSignature` and
/// `publicJwsSignature`. The expanded form of a passport dropped its product
/// name, its manufacturer, its materials and both of its signatures.
///
/// The field list is read from `Passport`'s own source rather than from a
/// fixture, following `gtin_enforcement.rs`. A fixture only shows the keys it
/// happens to populate — and fifteen of these fields are
/// `skip_serializing_if`, so a fixture that left one `None` would prove
/// nothing about it. The source cannot omit a field that exists.
#[test]
fn every_passport_key_has_a_term_and_every_term_has_a_key() {
    let emitted = passport_wire_keys();
    assert!(
        emitted.len() > 30,
        "only {} fields parsed out of Passport — the reader broke, not the context",
        emitted.len()
    );

    let ctx = context_value();
    let terms = ctx
        .as_array()
        .expect("@context is an array")
        .iter()
        .find(|e| e.is_object())
        .and_then(Value::as_object)
        .expect("the context carries an inline term map");

    // `@version` is a keyword, `dpp` and `gs1` declare prefixes, and
    // `productIdentifier` is a key *inside* `productGroupData` rather than on
    // the envelope. Everything else in this map must name an envelope key or a
    // member of the passport header.
    let structural = ["@version", "dpp", "gs1", "productIdentifier"];

    for (term, _) in terms
        .iter()
        .filter(|(t, _)| !structural.contains(&t.as_str()))
    {
        assert!(
            emitted.contains(term) || PassportHeader::MEMBERS.contains(&term.as_str()),
            "term `{term}` defines a key neither a passport nor its header emits, so it \
             expands nothing: the field was renamed and the term left behind, or the \
             term was a guess"
        );
    }

    for key in &emitted {
        assert!(
            terms.contains_key(key),
            "`{key}` is emitted by Passport and has no term, so it and everything \
             inside it is dropped on expansion"
        );
    }
    // 🚨 And each envelope term points into our own namespace. The context's
    // rule is that `dpp:` is the only prefix it mints into — the single foreign
    // term, `gs1:gtin`, is foreign because `dpp-vocab` holds a provenance
    // record for it, and it is scoped under `productIdentifier` rather than
    // sitting out here. A term that quietly acquired someone else's prefix
    // would be an unsupported claim about their vocabulary, which is what the
    // register exists to prevent.
    for key in &emitted {
        if key == "id" {
            continue; // aliases the `@id` keyword; its target is pinned in dpp-vc
        }
        // A term is either a compact IRI or an expanded definition, and the
        // namespace rule is about the IRI either way: `personalData` is
        // expanded only to type its value `@json`.
        let iri = terms[key]
            .as_str()
            .or_else(|| terms[key].get("@id").and_then(Value::as_str))
            .unwrap_or_default();
        assert!(
            iri.starts_with("dpp:"),
            "`{key}` maps to `{iri}`, which is outside our namespace: a foreign prefix needs a dpp-vocab record and a scoped definition"
        );
    }
}

/// Every member of the EN 18223 passport header has a term, so a document that
/// states one does not lose it on expansion.
#[test]
fn every_header_member_has_a_term() {
    let header = PassportHeader::from_passport(&headed_passport(), "urn:example:passport-schema")
        .expect("the passport has a header");
    let written = serde_json::to_value(header).expect("serialises");
    let members = written.as_object().expect("an object");
    // Every optional member is present, so the loop below covers all of them.
    assert_eq!(members.len(), PassportHeader::MEMBERS.len(), "{members:?}");

    let context = context_value();
    let terms = context
        .as_array()
        .expect("@context is an array")
        .iter()
        .find_map(Value::as_object)
        .expect("the context carries an inline term map");
    for member in members.keys() {
        let iri = terms
            .get(member)
            .and_then(|term| term.as_str().or_else(|| term["@id"].as_str()));
        assert_eq!(iri, Some(format!("dpp:{member}").as_str()), "{member}");
    }
}

/// A published passport that records every value a header takes.
fn headed_passport() -> Passport {
    let mut passport = projected_battery::passport("ev");
    passport.qr_code_url = Some("https://id.example/01/09506000134352/21/A1".into());
    let operator = &mut passport
        .responsible_operator
        .as_mut()
        .expect("the fixture records an operator")
        .operator;
    operator.eu_operator_id = Some("529900T8BM49AURSDO55".into());
    operator.eu_operator_id_scheme = Some("lei".into());
    passport.facility = Some(FacilitySnapshot {
        scheme: "gln".into(),
        value: "4012345000009".into(),
        name: "Example Cell Works plant".into(),
        country: "ES".into(),
        address: None,
        locality: None,
        region: None,
        identifier: None,
    });
    passport
}

/// The wire key of every field on `Passport`, read from its declaration.
///
/// `Passport` is `#[serde(rename_all = "camelCase")]` with no per-field
/// `rename`, so the wire key of each field is its name in camelCase and nothing
/// else. A field marked `#[serde(skip)]` is never written, so it has no wire key
/// and is not returned. Both are asserted here rather than assumed: a `rename`,
/// or a `skip` in another spelling, would make this conversion quietly wrong,
/// which is the same class of defect the test exists to catch.
fn passport_wire_keys() -> Vec<String> {
    /// The attribute of a field that is never written.
    const SKIPPED: &str = "#[serde(skip)]";

    let source = std::fs::read_to_string(
        // CARGO_MANIFEST_DIR is crates/dpp-tests.
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("crates/dpp-tests sits two levels below the workspace root")
            .join("crates/dpp-domain/src/passport/record.rs"),
    )
    .expect("Passport's source is readable");

    let start = source
        .find("pub struct Passport {")
        .expect("the Passport declaration");
    let body = &source[start
        ..source[start..]
            .find(
                "
}",
            )
            .expect("the end of the declaration")
            + start];

    assert!(
        source[..start].contains(r#"#[serde(rename_all = "camelCase")]"#),
        "Passport is no longer camelCase — this conversion is now wrong"
    );
    assert!(
        !body.contains("rename ="),
        "a field carries an explicit serde rename; read it rather than deriving it"
    );
    let other_attributes = body.replace(SKIPPED, "");
    assert!(
        !other_attributes.contains("skip)") && !other_attributes.contains("skip,"),
        "a field is skipped in a spelling this reader does not know"
    );

    let mut skipped = false;
    body.lines()
        .filter_map(|line| {
            skipped |= line.trim() == SKIPPED;
            let field = line.strip_prefix("    pub ")?;
            (!std::mem::take(&mut skipped)).then_some(field)
        })
        .filter_map(|rest| rest.split(':').next())
        .filter(|name| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit())
        })
        .map(|name| {
            let mut parts = name.split('_');
            let head = parts.next().unwrap_or_default().to_owned();
            parts.fold(head, |mut acc, part| {
                let mut chars = part.chars();
                if let Some(first) = chars.next() {
                    acc.push(first.to_ascii_uppercase());
                    acc.push_str(chars.as_str());
                }
                acc
            })
        })
        .collect()
}

/// 🚨 The passport's `@context` fetches nothing, and that is now the property.
///
/// A string entry is a fetch the consumer performs at expansion time, and one
/// that fails takes the whole document with it: a conforming processor raises a
/// remote-context load error, a lenient one silently drops every term it cannot
/// define. Either way the `ld+json` door conveys no linked data — worse than
/// serving plain JSON, because an `@context` is itself a claim that the document
/// is semantically resolvable.
///
/// With every term inline there is nothing left to fetch, so that failure mode
/// is gone rather than merely unlikely. It is pinned here because
/// `every_remote_context_is_verified_resolvable` now passes *vacuously* — a
/// check over an empty set says nothing, and this is the sentence it used to be
/// saying.
#[test]
fn the_passport_context_fetches_nothing() {
    let ctx = context_value();
    let entries = ctx.as_array().expect("@context is an array");

    let fetched: Vec<&str> = entries.iter().filter_map(Value::as_str).collect();
    assert!(
        fetched.is_empty(),
        "the passport context would fetch {fetched:?} at expansion time"
    );
    assert_eq!(
        entries.len(),
        1,
        "expected exactly one entry, the inline term map"
    );
}

/// 🚨 The access credential's context redefines nothing the base context
/// protects, and defines a term for every key its subject emits.
///
/// Neither was true, and neither failed anything. The base context
/// (`credentials/v2`) protects `name` as `https://schema.org/name`, so the
/// inline `"name": "dpp:name"` made a conforming processor refuse every access
/// credential outright. And the subject serialises `productGroups` while the
/// inline term was spelled `product_groups`, so the key had no term and was
/// dropped on expansion without an error. An independent processor found both
/// (see `.github/workflows/jsonld-oracle.yml`).
///
/// This is the cheap half of that check, for the gate that runs no Python: it
/// reads the key set off the serialised subject, as
/// `every_passport_wire_key_has_a_term` does for the passport, rather than
/// listing it here.
#[test]
fn the_access_credential_context_defines_what_its_subject_emits_and_redefines_no_base_term() {
    // Defined by the base context, which this one is layered on, and protected
    // there: an inline term of the same name is a processing error.
    const DEFINED_BY_THE_BASE: &[&str] = &["name"];
    // `id` is an alias of `@id`, which the base context also defines.
    const ALIASES: &[&str] = &["id"];

    let mut subject = make_subject(
        "did:web:holder.example.com",
        "Test Holder",
        CredentialRole::AuthorisedRepairer,
        vec!["textile".into()],
    );
    // Each list is skipped when empty, so a subject that leaves one empty
    // would leave its key out of the set this test reads.
    subject.product_categories = vec!["apparel".into()];
    subject.passports = vec![dpp_domain::PassportId::new()];

    let credential = CredentialBuilder::new("did:web:issuer.example.com".into(), subject).build();
    let terms = credential
        .context
        .iter()
        .find_map(Value::as_object)
        .expect("the context carries an inline term map");

    for protected in DEFINED_BY_THE_BASE {
        assert!(
            !terms.contains_key(*protected),
            "`{protected}` is defined and protected by the base context, so redefining it \
             makes a conforming processor refuse the whole credential"
        );
    }

    let emitted = serde_json::to_value(&credential.credential_subject).expect("serialises");
    for key in emitted.as_object().expect("a subject is an object").keys() {
        if DEFINED_BY_THE_BASE.contains(&key.as_str()) || ALIASES.contains(&key.as_str()) {
            continue;
        }
        assert!(
            terms.contains_key(key),
            "`{key}` is emitted by the access credential's subject and has no term, so it is \
             dropped on expansion"
        );
    }
}
