//! The European Commission's battery passport model, release 2.0.0: that the vendored copy is the
//! one the Commission published, and that its JSON Schemas judge a passport here, offline.
//!
//! The judge is tried on the Commission's own fifteen example passports before anything of ours is
//! put to it. Each must pass, and each must fail once a member it owes is gone, so a pass of ours
//! later means something. See `fixtures/commission-battery/NOTICE.md`.
//!
//! # What this cannot prove
//!
//! The schemas check structure. The rules about values are in the SHACL shapes, which need an RDF
//! processor. `.github/oracle/battery-commission` has one and runs the shapes of release 1.0.0. Nothing
//! judges those of release 2.0.0 yet.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use jsonschema::{Retrieve, Uri, Validator};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// The battery kinds the model has a subgroup for: electric vehicles, industry, light transport.
const SUBGROUPS: [&str; 3] = ["evb", "ind", "lmt"];

/// The views of a passport, each with a schema of its own: the public one and three restricted.
const LEVELS: [&str; 4] = ["pub", "res1", "res2", "res3"];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/commission-battery")
}

/// Every file of the release, by its path in it.
fn release() -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).expect("a directory of the release") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                walk(&path, root, out);
            } else {
                let name = path.strip_prefix(root).expect("under the root");
                let name = name.to_string_lossy().replace('\\', "/");
                out.insert(name, fs::read(&path).expect("a file of the release"));
            }
        }
    }
    let root = fixtures().join("2.0.0");
    let mut out = BTreeMap::new();
    walk(&root, &root, &mut out);
    out
}

/// Serves the release's schemas under the `$id` each has. Nothing is fetched.
struct Vendored(BTreeMap<String, Value>);

impl Retrieve for Vendored {
    fn retrieve(
        &self,
        uri: &Uri<String>,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let schema = self.0.get(uri.as_str()).cloned();
        schema.ok_or_else(|| format!("{uri} is not in the release").into())
    }
}

fn json(files: &BTreeMap<String, Vec<u8>>, name: &str) -> Value {
    let bytes = files.get(name).unwrap_or_else(|| panic!("no {name}"));
    serde_json::from_slice(bytes).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The Commission's schema for one view of one kind of battery. It checks `format` as well, which
/// a validator of this draft does only when it is told to.
fn judge(files: &BTreeMap<String, Vec<u8>>, subgroup: &str, level: &str) -> Validator {
    let schemas = files
        .keys()
        .filter(|name| name.ends_with(".schema.json"))
        .map(|name| json(files, name))
        .map(|schema| (schema["$id"].as_str().expect("an $id").to_owned(), schema))
        .collect();
    let entry = format!(
        "products/batteries/subgroups/{subgroup}/2.0.0/schemas/{level}-{subgroup}.schema.json"
    );
    jsonschema::draft202012::options()
        .with_retriever(Vendored(schemas))
        .should_validate_formats(true)
        .build(&json(files, &entry))
        .unwrap_or_else(|e| panic!("{entry}: {e}"))
}

fn example(files: &BTreeMap<String, Vec<u8>>, subgroup: &str, name: &str) -> Value {
    json(
        files,
        &format!("products/batteries/subgroups/{subgroup}/2.0.0/tests/conforms/{name}.json"),
    )
}

/// A file that is changed, added or lost makes the copy something the Commission did not publish.
#[test]
fn the_vendored_files_are_the_bytes_recorded_here() {
    let list = fs::read_to_string(fixtures().join("2.0.0.sha256")).expect("the list of hashes");
    let recorded: BTreeMap<String, String> = list
        .lines()
        .map(|line| line.split_once("  ").expect("a hash, two spaces, a path"))
        .map(|(hash, name)| (name.to_owned(), hash.to_owned()))
        .collect();
    let found: BTreeMap<String, String> = release()
        .into_iter()
        .map(|(name, bytes)| (name, hex::encode(Sha256::digest(&bytes))))
        .collect();
    assert_eq!(recorded.len(), 85);
    assert_eq!(found, recorded);
}

/// A passport with everything in it is judged by all four schemas, and a view by its own.
#[test]
fn the_commissions_examples_pass_its_schemas() {
    let files = release();
    for subgroup in SUBGROUPS {
        let whole = example(&files, subgroup, &format!("batteries-{subgroup}"));
        for level in LEVELS {
            let judge = judge(&files, subgroup, level);
            let view = example(&files, subgroup, &format!("{level}-batteries-{subgroup}"));
            for (what, passport) in [("the whole passport", &whole), ("its view", &view)] {
                let wrong: Vec<_> = judge.iter_errors(passport).map(|e| e.to_string()).collect();
                assert!(wrong.is_empty(), "{subgroup} {level}, {what}: {wrong:#?}");
            }
        }
    }
}

/// The schemas refuse as well as accept: an example without a member it owes fails its own view.
#[test]
fn an_example_without_what_it_owes_fails() {
    let files = release();
    for subgroup in SUBGROUPS {
        for (level, owed) in [
            ("pub", "batteryChemistry"),
            ("res1", "sparePartReplacementDetails"),
            ("res2", "complianceTestReportResults"),
            ("res3", "batteryStatus"),
        ] {
            let judge = judge(&files, subgroup, level);
            let view = example(&files, subgroup, &format!("{level}-batteries-{subgroup}"));
            let mut without = view;
            let removed = without.as_object_mut().expect("an object").remove(owed);
            assert!(removed.is_some(), "{subgroup} {level} has {owed}");
            assert!(
                !judge.is_valid(&without),
                "{subgroup} {level} without {owed}"
            );
        }
    }
}

/// `format` is checked too, so a bare GTIN is no identifier of a product. Only the public schema
/// asks: a restricted one takes it, so a view that passes its own schema can still be wrong there.
#[test]
fn a_bare_gtin_is_no_product_identifier_in_the_public_view() {
    let files = release();
    for subgroup in SUBGROUPS {
        for level in LEVELS {
            let mut view = example(&files, subgroup, &format!("{level}-batteries-{subgroup}"));
            view["uniqueProductIdentifier"] = "09506000134352".into();
            let passes = judge(&files, subgroup, level).is_valid(&view);
            assert_eq!(passes, level != "pub", "{subgroup} {level}");
        }
    }
}

const CHEMISTRY: &str = "products/batteries/2.0.0/vocabs/battery-chemistry";
const STATUS: &str = "products/batteries/2.0.0/vocabs/battery-status";
const SYMBOL: &str = "products/batteries/2.0.0/vocabs/battery-chemical-symbol";
const MATERIAL: &str = "core/2.0.0/vocabs/critical-raw-material";
const UNIT: &str = "core/2.0.0/vocabs/measurement-unit";

/// The codes of one of the release's vocabularies, in its order: the last part of each concept it
/// lists as a top concept.
fn codes(files: &BTreeMap<String, Vec<u8>>, vocabulary: &str) -> Vec<String> {
    let text = std::str::from_utf8(&files[&format!("{vocabulary}.ttl")]).expect("Turtle is UTF-8");
    let (_, list) = text
        .split_once("skos:hasTopConcept")
        .expect("a list of concepts");
    let (list, _) = list.split_once(';').expect("the end of the list");
    list.split(',')
        .map(|concept| {
            let (_, code) = concept.split_once(':').expect("a prefixed name");
            code.trim().to_owned()
        })
        .collect()
}

/// The chemistries a passport states by a code are the ones on the Commission's list, in its order.
/// `otherChemistry` stands for every other one, which a passport states as text.
#[test]
fn the_listed_chemistries_are_the_commissions() {
    let ours: Vec<&str> = dpp_rules::batteries::chemistry::LISTED_CHEMISTRIES
        .iter()
        .map(|listed| listed.code)
        .chain(["otherChemistry"])
        .collect();
    assert_eq!(codes(&release(), CHEMISTRY), ours);
}

/// The same for the critical raw materials. `none` says that a battery has none of them, which a
/// passport says with an empty list.
#[test]
fn the_critical_raw_materials_are_the_commissions() {
    let ours: Vec<&str> = dpp_rules::batteries::critical_raw_material::CRITICAL_RAW_MATERIALS
        .iter()
        .map(|listed| listed.code)
        .chain(["none"])
        .collect();
    assert_eq!(codes(&release(), MATERIAL), ours);
}

/// The lists the law closes stand in our schema, so they are compared as the schema has them.
/// `noneSymbol` says that a battery has no symbol, which a passport says by leaving the key out.
#[test]
fn the_codes_of_the_battery_schema_are_the_commissions() {
    let schemas = dpp_domain::schemas::VersionedSchemaRegistry::new();
    let (_, schema) = schemas.latest("battery").expect("a battery has a schema");
    let schema: Value = serde_json::from_str(schema).expect("JSON");
    let listed = |pointer: &str| -> Vec<String> {
        let mut codes: Vec<String> = schema
            .pointer(pointer)
            .and_then(Value::as_array)
            .unwrap_or_else(|| panic!("no list at {pointer}"))
            .iter()
            .filter_map(|code| code.as_str().map(str::to_owned))
            .collect();
        codes.sort();
        codes
    };
    let files = release();
    let theirs = |vocabulary: &str| {
        let mut codes = codes(&files, vocabulary);
        codes.sort();
        codes
    };

    assert_eq!(listed("/properties/batteryStatus/enum"), theirs(STATUS));
    let mut symbols = theirs(SYMBOL);
    symbols.retain(|code| code != "noneSymbol");
    assert_eq!(listed("/properties/chemicalSymbols/items/enum"), symbols);

    let units = theirs(UNIT);
    for histogram in ["temperatureHistogram", "stateOfChargeHistogram"] {
        let member = |name: &str| format!("/definitions/{histogram}/properties/{name}");
        let range = schema.pointer(&member("rangeUnit/const"));
        let range = range.and_then(Value::as_str).expect("one range unit");
        assert!(units.iter().any(|unit| unit == range), "{range}");
        for value in listed(&member("valueUnit/enum")) {
            assert!(units.contains(&value), "{value}");
        }
    }
}
