//! JSON-LD frame/strip round-trip tests.

use serde_json::json;

use super::super::*;

#[test]
fn frame_and_strip_round_trip() {
    // `id`, not `passportId`. This fixture carried the key the dead term named
    // rather than the one a passport emits, so it round-tripped a shape no
    // passport has — which is how a stale key survives a rename twice over.
    let passport = json!({ "id": "abc", "productGroup": "battery" });
    let framed = frame_passport(passport.clone());
    let stripped = strip_context(framed);
    assert_eq!(stripped["id"], "abc");
    assert!(stripped.get("@context").is_none());

    // And with an issued id, which framing writes as `urn:uuid:` and stripping
    // turns back.
    let passport =
        json!({ "id": dpp_domain::PassportId::new().to_string(), "productGroup": "battery" });
    assert_eq!(strip_context(frame_passport(passport.clone())), passport);
}

/// 🚨 `id` aliases the `@id` keyword, and that target is the whole point.
///
/// Pointed anywhere else — `dpp:id`, say — the passport stops being a node
/// with an identifier and becomes a node carrying a property that happens to
/// be called `id`, which is a different statement about the same document. It
/// would also stop layering after `credentials/v2` and `did/v1`: both protect
/// `id` as `@id`, and only an identical definition may restate a protected term.
#[test]
fn the_passport_names_itself_with_the_id_keyword() {
    assert_eq!(
        term_map()["id"],
        json!("@id"),
        "`id` must alias the @id keyword, or the passport stops identifying itself"
    );
}

/// 🚨 The name it gives itself is absolute, and is the subject of its credential.
///
/// A passport's `id` is a bare UUID, which as an `@id` is a relative IRI
/// reference: converting to RDF with no base dropped every statement about the
/// passport (jsonld.js reports a "relative @id reference"), and PyLD resolved it
/// against a base of its own, so a graph holding a passport and its credential
/// had two unrelated nodes.
#[test]
fn a_framed_passport_is_named_by_the_iri_its_credential_uses() {
    let id = dpp_domain::PassportId::new();
    let framed = frame_passport(json!({ "id": id.to_string(), "productGroup": "battery" }));

    assert_eq!(framed["id"], json!(crate::passport_iri(id)));
    assert_eq!(framed["id"], json!(format!("urn:uuid:{id}")));
}

/// Only the spelling a `PassportId` serialises to is rewritten. Anything else is
/// not an identifier this crate issued, and a name invented for it would be a
/// claim about something nobody issued.
#[test]
fn an_id_this_crate_did_not_issue_is_left_as_it_is() {
    let upper = dpp_domain::PassportId::new().to_string().to_uppercase();
    for id in ["abc", "urn:dpp:abc", upper.as_str()] {
        let framed = frame_passport(json!({ "id": id }));
        assert_eq!(framed["id"], json!(id), "{id}");
        assert_eq!(strip_context(framed)["id"], json!(id), "{id}");
    }
}

#[test]
fn frame_passport_preserves_non_object_payload() {
    // A non-object payload can't be merged into the context map, but it must be
    // returned intact rather than silently discarded into a bare envelope.
    let framed = frame_passport(json!("not-an-object"));
    assert_eq!(framed, json!("not-an-object"));
}

#[test]
fn strip_context_passes_through_non_object() {
    let array = json!(["a", "b"]);
    assert_eq!(strip_context(array.clone()), array);
}

// ─── Prefix provenance ───────────────────────────────────────────────────────

/// The term map emitted in `@context`, as `(term, target)` pairs.
fn term_map() -> serde_json::Map<String, serde_json::Value> {
    let context = context_value();
    let entries = context.as_array().expect("@context is an array");
    entries
        .iter()
        .find_map(|e| e.as_object())
        .expect("@context carries an inline term object")
        .clone()
}

/// Every prefix this context declares is either ours or backed by a record that
/// permits emission.
///
/// # What this closes
///
/// The prefix IRIs used to be literals here, with their provenance in a doc
/// comment. `dpp-vocab` exists because that class of claim was being kept at two
/// different standards of rigour — `dpp-aas` provenanced and gated, this one
/// neither — and the crate was carved to unify them. `dpp-aas` migrated; this
/// side did not, so the register had a consumer and a hold-out.
///
/// A doc comment is not a record. It cannot be queried, it does not carry a
/// `checkedOn` date the build can read, and nothing fails when the thing it
/// describes changes underneath it.
#[test]
fn every_declared_prefix_is_ours_or_permitted_by_a_record() {
    use dpp_vocab::{OWN_JSONLD_NAMESPACE, VocabularyRegister};

    let register = VocabularyRegister::new();
    let map = term_map();

    // A prefix declaration is a term whose target is an absolute IRI; a term
    // mapping (`gtin: gs1:gtin`) is compact and checked separately below.
    let prefixes: Vec<(String, String)> = map
        .iter()
        .filter_map(|(term, target)| {
            let target = target.as_str()?;
            (target.starts_with("http://") || target.starts_with("https://"))
                .then(|| (term.clone(), target.to_owned()))
        })
        .collect();

    assert!(
        !prefixes.is_empty(),
        "the context declares no prefixes at all"
    );

    for (term, iri) in prefixes {
        if iri == OWN_JSONLD_NAMESPACE {
            continue; // ours; needs no record
        }
        let record = register
            .all()
            .iter()
            .find(|v| v.contains(&iri))
            .unwrap_or_else(|| {
                panic!(
                    "prefix '{term}' declares {iri}, which no vocabulary record covers — \
                     add a record before naming someone else's vocabulary"
                )
            })
            .clone();
        assert!(
            record.permits_emission(),
            "prefix '{term}' declares {iri} from the '{}' record, which does not permit \
             emission ({:?}/{:?})",
            record.key,
            record.status,
            record.layer
        );
    }
}

/// Every compact term expands to an IRI the register permits.
///
/// The prefix check above is not sufficient on its own: declaring a permitted
/// prefix and then coining a term under it is still a claim about that
/// authority's vocabulary. This expands each compact value the way a JSON-LD
/// processor would and puts the result to the register.
#[test]
fn every_compact_term_expands_to_a_permitted_iri() {
    use dpp_vocab::{OWN_JSONLD_NAMESPACE, VocabularyRegister};

    let register = VocabularyRegister::new();
    let map = term_map();

    let prefixes: std::collections::HashMap<String, String> = map
        .iter()
        .filter_map(|(term, target)| {
            let target = target.as_str()?;
            target
                .starts_with("http")
                .then(|| (term.clone(), target.to_owned()))
        })
        .collect();

    let mut checked = 0usize;
    for (term, target) in &map {
        let Some(target) = target.as_str() else {
            continue;
        };
        let Some((prefix, suffix)) = target.split_once(':') else {
            continue;
        };
        let Some(base) = prefixes.get(prefix) else {
            continue; // not a compact form against a declared prefix
        };
        let expanded = format!("{base}{suffix}");
        checked += 1;

        if expanded.starts_with(OWN_JSONLD_NAMESPACE) {
            continue;
        }
        assert!(
            register.verdict(&expanded).is_permitted(),
            "term '{term}' expands to {expanded}, which the register does not permit: {}",
            register.verdict(&expanded).reason()
        );
    }

    assert!(
        checked > 0,
        "no compact terms were expanded — the check would pass vacuously"
    );
}

/// The `gs1:` prefix in the context is the one the record carries.
///
/// Pins the derivation rather than the value: if the record's `namespaceIri`
/// moves, the context must move with it, and a literal here would silently not.
#[test]
fn the_gs1_prefix_matches_its_record() {
    use dpp_vocab::VocabularyRegister;

    let register = VocabularyRegister::new();
    let recorded = register
        .all()
        .iter()
        .find(|v| v.key == "gs1")
        .expect("gs1 record")
        .namespace_iri
        .clone()
        .expect("gs1 record carries a namespaceIri");

    assert_eq!(
        term_map()["gs1"].as_str().expect("gs1 prefix is a string"),
        recorded,
        "the context must declare the prefix the record records, not a copy of it"
    );
}

/// Every envelope key a passport serialises has a term in this context.
///
/// This is the property the change is named for, and it was held by hand.
/// `PASSPORT_TERMS` here and `PASSPORT_WIRE_KEYS` in the domain are two lists in
/// two crates with nothing between them: adding an envelope field and
/// forgetting the term costs nothing at compile time, and produces a passport
/// whose new key expands to no IRI at all — dropped by a lenient processor,
/// silently, in the one document whose whole job is to say what the keys mean.
///
/// 🚨 Not hypothetical. `carrierSerial` was added to the envelope while this
/// work was open, and nothing noticed until it was rebased — by which point
/// the context was a key short and every gate was still green.
#[test]
fn every_passport_wire_key_has_a_term() {
    let map = term_map();
    let missing: Vec<&str> = dpp_domain::PASSPORT_WIRE_KEYS
        .iter()
        .copied()
        .filter(|key| !map.contains_key(*key))
        .collect();
    assert!(
        missing.is_empty(),
        "envelope keys carrying no JSON-LD term: {missing:?}"
    );
}

/// Every term minted under our own namespace is named after its own key.
///
/// [`every_compact_term_expands_to_a_permitted_iri`] deliberately skips these —
/// the register has nothing to say about a namespace we mint ourselves — so
/// nothing checked that `productGroup` expands to `dpp:productGroup` rather
/// than to `dpp:product_group`. One term did not, and it was caught by reading
/// the table rather than by running anything.
///
/// A processor does not care: an IRI is opaque to it. A reader does, and so
/// does anyone mapping this vocabulary onto another. An IRI *is* the term's
/// identity, so the disagreement is not a typo that can be fixed later once
/// passports exist to mean something by it.
///
/// Only our own namespace is held to this. A `gs1:` local name belongs to GS1
/// and may legitimately differ from the key chosen for it here.
#[test]
fn every_term_in_our_namespace_is_named_after_its_key() {
    let mut checked = 0usize;
    for (term, target) in term_map() {
        // A term that has a scope, or is typed, is an object whose IRI is its `@id`.
        let iri = target
            .as_str()
            .or_else(|| target.get("@id").and_then(serde_json::Value::as_str));
        let Some(local) = iri.and_then(|t| t.strip_prefix("dpp:")) else {
            continue;
        };
        checked += 1;
        assert_eq!(
            local, term,
            "term '{term}' mints '{local}' under our own namespace"
        );
    }
    assert!(
        checked > 0,
        "no terms were checked — this would pass vacuously"
    );
}

/// 🚨 `personalData` is keyed by field paths, which are neither terms nor IRIs,
/// so as a plain term every key would be dropped on expansion and the
/// operator's signed statements would expand to nothing. As `@json` the value
/// is carried whole.
#[test]
fn personal_data_is_carried_as_a_json_literal() {
    assert_eq!(
        term_map()["personalData"],
        json!({ "@id": "dpp:personalData", "@type": "@json" })
    );
}

/// 🚨 `contentSpecifications` holds IRIs, and its entries must stay string
/// literals. Typed `@id`, each Commission IRI would become a node in the
/// passport's graph, a statement about a resource this passport does not
/// describe. The term is a plain IRI mapping, with no `@type` at all.
#[test]
fn content_specifications_are_carried_as_string_literals_never_as_nodes() {
    let term = &term_map()["contentSpecifications"];
    assert_eq!(term, &json!("dpp:contentSpecifications"));
    assert!(
        term.get("@type").is_none(),
        "a content specification IRI must never be typed, least of all `@id`"
    );
}
