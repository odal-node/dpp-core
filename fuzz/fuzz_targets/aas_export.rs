#![no_main]
//! The Asset Administration Shell a passport is handed out as. The fuzzer changes the
//! document of any product group that states every field its group has, and the target builds
//! the shell for one reader from each result that is still a valid passport.
//! Property: the export is refused with a reason, or it is one the metamodel allows (its
//! published schemas of three revisions, the characters it takes, the text its value types
//! take, one name for each sibling), and no text of the passport is in it that the reader's
//! own view does not hold.

#[path = "../common/edits.rs"]
mod edits;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use arbitrary::Arbitrary;
use dpp_aas::{
    AasDataType, AasEnvironment, AasError, AasSubmodelElement, AssetIdentity, build_aas_environment,
};
use dpp_domain::access::{ProductGroupAccessPolicy, filter_by_classes};
use dpp_domain::{Disclosure, DisclosureSet, Passport, ProductGroup, ProductGroupCatalog};
use dpp_tests::fixtures::passport_with;
use jsonschema::Validator;
use libfuzzer_sys::fuzz_target;
use serde_json::{Value, json};

/// What the readers of a battery see, and what a business reads of another product.
const SETS: [DisclosureSet; 5] = [
    DisclosureSet::PUBLIC,
    DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Individual]),
    DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Conformity]),
    DisclosureSet::of(&[Disclosure::Restricted]),
    DisclosureSet::of(&[Disclosure::Individual]),
];

#[derive(Arbitrary, Debug)]
struct Input {
    group: u8,
    classes: u8,
    /// Which published schema the shell is held to. One a run, because each is large.
    revision: u8,
    edits: Vec<edits::Edit>,
}

macro_rules! documents {
    ($($group:literal),+) => {
        [$(($group, include_str!(concat!(
            "../../crates/dpp-domain/tests/fixtures/full-documents/", $group, ".json"
        )))),+]
    };
}

/// A passport of every product group, stating every field its group has.
static PASSPORTS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    let catalog = ProductGroupCatalog::new();
    documents!(
        "aluminium",
        "battery",
        "construction",
        "detergent",
        "electronics",
        "furniture",
        "mattress",
        "steel",
        "textile",
        "toy",
        "tyre"
    )
    .iter()
    .map(|(group, data)| {
        let version = catalog
            .current_schema_version(group)
            .expect("a known group");
        let data = serde_json::from_str(data).expect("a full document is JSON");
        let mut passport = passport_with(&ProductGroup::from_wire_tag(group), version, data);
        for (field, value) in [
            ("serialNumber", json!("SN-0001")),
            ("batchId", json!("LOT-0001")),
            ("co2ePerUnit", json!(12.5)),
            (
                "materials",
                json!([{ "name": "steel sheet", "weightKg": 0.3, "recycled": true }]),
            ),
        ] {
            let mut with = passport.clone();
            with[field] = value;
            if read(with.clone()).is_some() {
                passport = with;
            }
        }
        for classes in SETS {
            let read = read(passport.clone()).unwrap_or_else(|| panic!("{group}: no passport"));
            let shell = export(&read, classes).unwrap_or_else(|e| panic!("{group}: {e}"));
            assert!(
                shell.submodels.len() > 5,
                "{group}: the shell states nothing"
            );
            for revision in 0..3 {
                check(&shell, &read, classes, revision);
            }
        }
        passport
    })
    .collect()
});

/// What each reader may see of the current version of each product group. Read once: a
/// policy is read from the whole schema.
static POLICIES: LazyLock<BTreeMap<String, ProductGroupAccessPolicy>> = LazyLock::new(|| {
    ProductGroupCatalog::new()
        .all()
        .iter()
        .map(|group| {
            let policy =
                ProductGroupAccessPolicy::for_passport(&group.key, &group.current_schema_version)
                    .expect("the current version has a policy");
            (group.key.clone(), policy)
        })
        .collect()
});

/// The published schemas, with the one pattern a Rust regular expression cannot state
/// written so that it can: the characters XML takes.
static SCHEMAS: LazyLock<Vec<(&str, Validator)>> = LazyLock::new(|| {
    [
        (
            "3.0",
            include_str!("../../crates/dpp-tests/fixtures/aas/aas-3.0.json"),
        ),
        (
            "3.1",
            include_str!("../../crates/dpp-tests/fixtures/aas/aas-3.1.json"),
        ),
        (
            "3.2",
            include_str!("../../crates/dpp-tests/fixtures/aas/aas-3.2.json"),
        ),
    ]
    .into_iter()
    .map(|(revision, text)| {
        let mut schema: Value = serde_json::from_str(text).expect("the schema is JSON");
        assert!(
            xml_characters(&mut schema) > 20,
            "{revision}: no such pattern"
        );
        let validator = jsonschema::validator_for(&schema).expect("the schema compiles");
        (revision, validator)
    })
    .collect()
});

fn xml_characters(node: &mut Value) -> usize {
    match node {
        Value::Object(map) => {
            let mut found = 0;
            if let Some(Value::String(pattern)) = map.get_mut("pattern")
                && pattern.contains("\\ud800")
            {
                *pattern =
                    r"^[\x09\x0a\x0d\x20-\x{d7ff}\x{e000}-\x{fffd}\x{10000}-\x{10ffff}]*$".into();
                found = 1;
            }
            found + map.values_mut().map(xml_characters).sum::<usize>()
        }
        Value::Array(items) => items.iter_mut().map(xml_characters).sum(),
        _ => 0,
    }
}

/// The passport a document is, where it is one that validates.
fn read(document: Value) -> Option<Passport> {
    serde_json::from_value::<Passport>(document)
        .ok()
        .filter(|passport| passport.validate().is_ok())
}

fn export(passport: &Passport, classes: DisclosureSet) -> Result<AasEnvironment, AasError> {
    let identity = AssetIdentity::from_passport(passport).unwrap_or(AssetIdentity::Named {
        name: "internalAssetKey",
        value: "PLANT-7/LINE-2",
    });
    build_aas_environment(passport, identity, classes)
}

/// The texts in `value` that are long enough not to be there by chance.
fn texts(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::String(text) if text.chars().count() > 7 => {
            found.insert(text.clone());
        }
        Value::Object(map) => map.values().for_each(|child| texts(child, found)),
        Value::Array(items) => items.iter().for_each(|child| texts(child, found)),
        _ => {}
    }
}

fn is_lexical(text: &str, value_type: &AasDataType) -> bool {
    match value_type {
        AasDataType::Double => {
            matches!(text, "INF" | "-INF" | "NaN")
                || (text.parse::<f64>().is_ok()
                    && text
                        .bytes()
                        .all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b)))
        }
        AasDataType::Integer => text.parse::<i128>().is_ok(),
        AasDataType::Boolean => matches!(text, "true" | "false"),
        AasDataType::Date => text.parse::<chrono::NaiveDate>().is_ok(),
        AasDataType::DateTime => chrono::DateTime::parse_from_rfc3339(text).is_ok(),
        _ => true,
    }
}

fn check_elements(elements: &[AasSubmodelElement], path: &str) {
    let mut names = BTreeSet::new();
    for element in elements {
        let name = element.id_short();
        assert!(names.insert(name), "{path}: two elements are called {name}");
        match element {
            AasSubmodelElement::Property(p) => assert!(
                is_lexical(&p.value, &p.value_type),
                "{path}.{name}: {:?} is not a {:?}",
                p.value,
                p.value_type
            ),
            AasSubmodelElement::SubmodelElementCollection(c) => {
                check_elements(&c.value, &format!("{path}.{name}"));
            }
            _ => {}
        }
    }
}

fn check(shell: &AasEnvironment, passport: &Passport, classes: DisclosureSet, revision: u8) {
    for submodel in &shell.submodels {
        check_elements(&submodel.submodel_elements, &submodel.id_short);
    }
    let shell = serde_json::to_value(shell).expect("a shell serialises");
    let (revision, schema) = &SCHEMAS[usize::from(revision) % SCHEMAS.len()];
    if !schema.is_valid(&shell) {
        let error = schema.iter_errors(&shell).next().expect("an error");
        panic!("AAS {revision} refuses {}: {error}", error.instance_path());
    }

    let (mut stated, mut shown, mut exported) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    let passport = serde_json::to_value(passport).expect("a passport serialises");
    let group = passport["productGroup"].as_str().expect("a group");
    let view = filter_by_classes(&passport, &POLICIES[group], classes).filtered_data;
    texts(&view, &mut shown);
    texts(&passport, &mut stated);
    texts(&shell, &mut exported);
    for text in stated.difference(&shown) {
        assert!(
            !exported.contains(text),
            "{classes:?} is not shown {text:?}, and the shell holds it"
        );
    }
}

fuzz_target!(|input: Input| {
    let mut document = PASSPORTS[usize::from(input.group) % PASSPORTS.len()].clone();
    edits::apply(&mut document, &input.edits);
    let Some(passport) = read(document) else {
        return;
    };
    let classes = SETS[usize::from(input.classes) % SETS.len()];
    match export(&passport, classes) {
        Ok(shell) => check(&shell, &passport, classes, input.revision),
        // Said of a passport that is valid and that no shell can carry as it is.
        Err(
            AasError::LanguageTextTooLong { .. }
            | AasError::UnwritableCharacter { .. }
            | AasError::ValueTooLong { .. }
            | AasError::UnusableAssetIdentity(_),
        ) => {}
        Err(error) => panic!("a valid passport has no shell: {error}"),
    }
});
