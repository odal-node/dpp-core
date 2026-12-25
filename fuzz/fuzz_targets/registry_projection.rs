#![no_main]
//! A battery passport as the documents the Commission's battery model has. The fuzzer takes
//! members out of the full passport of each battery category the model covers and changes what
//! is left, and the target projects each result that is still a valid passport.
//! Property: the projection is refused for a value the model has no concept for, or it is
//! complete. Every element the model names for a battery category and an access level is
//! stated or listed as left out with a reason, never both, never at another level, and
//! whatever the passport holds, that inventory is the one an unchanged passport gives.

#[path = "../common/edits.rs"]
mod edits;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use arbitrary::Arbitrary;
use dpp_domain::{Passport, ProductGroup, ProductGroupCatalog, ProductGroupData};
use dpp_registry::semantic::{AccessLevel, BatteryProjection, ProjectionError, project_battery};
use dpp_tests::fixtures::passport_with;
use libfuzzer_sys::fuzz_target;
use serde_json::{Value, json};

#[derive(Arbitrary, Debug)]
struct Input {
    category: u8,
    without: Vec<u16>,
    edits: Vec<edits::Edit>,
}

/// The names of the elements of each level: what a projection states or lists.
type Inventory = BTreeMap<&'static str, BTreeSet<String>>;

struct Category {
    passport: Value,
    /// Where each member of the battery's own data is, at any depth.
    members: Vec<String>,
    inventory: Inventory,
}

static CATEGORIES: LazyLock<BTreeMap<&str, Category>> = LazyLock::new(|| {
    ["ev", "industrial", "lmt"]
        .into_iter()
        .map(|name| {
            let passport = battery(name);
            let read = read(passport.clone()).unwrap_or_else(|| panic!("{name}: no passport"));
            let projection = project_battery(&read).unwrap_or_else(|e| panic!("{name}: {e}"));
            let inventory = inventory(&projection);
            assert!(inventory["pub"].len() > 25, "{name}: {inventory:?}");
            let mut members = Vec::new();
            members_of(
                &passport["productGroupData"],
                "/productGroupData",
                &mut members,
            );
            let category = Category {
                passport,
                members,
                inventory,
            };
            (name, category)
        })
        .collect()
});

fn members_of(value: &Value, path: &str, members: &mut Vec<String>) {
    if let Value::Object(map) = value {
        for (name, child) in map {
            let path = format!("{path}/{name}");
            members_of(child, &path, members);
            members.push(path);
        }
    }
}

/// Takes one member out of `document`, where an edit before it left one.
fn drop_member(document: &mut Value, pointer: &str) {
    if let Some((parent, name)) = pointer.rsplit_once('/')
        && let Some(Value::Object(map)) = document.pointer_mut(parent)
    {
        map.remove(name);
    }
}

/// The full battery document, as a battery of `category` with the state of health that
/// category has.
fn battery(category: &str) -> Value {
    let mut data: Value = serde_json::from_str(include_str!(
        "../../crates/dpp-domain/tests/fixtures/full-documents/battery.json"
    ))
    .expect("the full document is JSON");
    data["batteryType"] = json!(category);
    if category != "ev" {
        data["stateOfHealth"] = json!({
            "parameterSet": "stationaryOrLmt",
            "remainingCapacityPct": 90.0,
            "remainingCapacityAh": 88.5,
            "remainingPowerCapabilityW": 3100.0,
            "remainingRoundTripEfficiencyPct": 90.0,
            "selfDischargeRatePctPerMonth": 1.5,
            "selfDischargeRateSeries": [
                { "recordedAt": "2027-06-01T08:00:00Z", "value": 1.5, "unit": "percentPerMonth" },
                { "recordedAt": "2027-07-01T08:00:00Z", "value": 18.6, "unit": "percentPerYear" }
            ],
            "ohmicResistanceMohm": 12.0
        });
    }
    let catalog = ProductGroupCatalog::new();
    let version = catalog
        .current_schema_version("battery")
        .expect("a known group");
    let mut passport = passport_with(&ProductGroup::Battery, version, data);
    passport["serialNumber"] = json!("SN-0001");
    passport
}

/// The passport a document is, where it is one that validates.
fn read(document: Value) -> Option<Passport> {
    serde_json::from_value::<Passport>(document)
        .ok()
        .filter(|passport| passport.validate().is_ok())
}

fn assert_no_null(value: &Value, path: &str) {
    match value {
        Value::Null => panic!("{path} is stated as nothing, and is not listed as left out"),
        Value::Object(map) => map
            .iter()
            .for_each(|(name, child)| assert_no_null(child, &format!("{path}.{name}"))),
        Value::Array(items) => items.iter().for_each(|item| assert_no_null(item, path)),
        _ => {}
    }
}

fn inventory(projection: &BatteryProjection) -> Inventory {
    let levels: Vec<AccessLevel> = projection.documents.keys().copied().collect();
    assert_eq!(levels, AccessLevel::ALL, "one document for each level");
    projection
        .documents
        .iter()
        .map(|(level, document)| {
            let key = level.key();
            assert_no_null(document, key);
            let mut names: BTreeSet<String> = document
                .as_object()
                .expect("a document is an object")
                .keys()
                .cloned()
                .collect();
            for omitted in projection.omitted.iter().filter(|o| o.level == *level) {
                let element = omitted.element;
                assert!(
                    !omitted.reason.trim().is_empty(),
                    "{key}.{element}: no reason"
                );
                // A name with a dot is one member of an element, which stands or falls alone.
                let stated = document.pointer(&format!("/{}", element.replace('.', "/")));
                assert!(
                    stated.is_none() && (element.contains('.') || names.insert(element.to_owned())),
                    "{key}.{element} is listed twice, or stated and listed as left out"
                );
            }
            (key, names)
        })
        .collect()
}

fuzz_target!(|input: Input| {
    let n = usize::from(input.category) % CATEGORIES.len();
    let category = CATEGORIES.values().nth(n).expect("a category");
    let mut document = category.passport.clone();
    for n in input.without.iter().take(6) {
        let n = usize::from(*n) % category.members.len();
        drop_member(&mut document, &category.members[n]);
    }
    edits::apply(&mut document, &input.edits);
    let Some(passport) = read(document) else {
        return;
    };
    let Some(ProductGroupData::Battery(battery)) = &passport.product_group_data else {
        assert!(matches!(
            project_battery(&passport),
            Err(ProjectionError::NotABattery)
        ));
        return;
    };
    let category = CATEGORIES.get(battery.battery_type.wire_str());
    match (project_battery(&passport), category) {
        (Ok(projection), Some(category)) => {
            assert_eq!(inventory(&projection), category.inventory);
        }
        (Ok(_), None) => panic!("a battery the model has no document for was projected"),
        (Err(ProjectionError::NotABattery), _) => panic!("a battery is not read as one"),
        (Err(ProjectionError::NoSubgroup { .. }), Some(_)) => {
            panic!("a battery category the model covers has no subgroup")
        }
        (Err(_), _) => {}
    }
});
