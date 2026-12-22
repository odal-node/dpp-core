//! The schema and the typed model agree on every date they both read (#777).
//!
//! A schema that declares a date as a plain string accepts any text, so a document can
//! pass validation and still fail to deserialise as the typed product-group data. The
//! battery `recordedAt` of an operating condition and of a state-of-charge reading, and
//! the electronics `firmwareUpdateUntil`, are typed as `DateTime<Utc>`, yet their schemas
//! said only `string`. A `pattern` is not a date either: `2026-02-30` matches
//! `^[0-9]{4}-[0-9]{2}-[0-9]{2}$`, and a `NaiveDate` refuses it. Each such field declares
//! the format its Rust type requires, in a new schema version, because a released version
//! is never edited.
//!
//! `schema_and_typed_data_agree_on_dates` runs a table of values through the current schema
//! and through the typed model, and fails where they differ or where either disagrees with
//! the expected verdict. `every_typed_date_field_declares_its_format` holds the format of
//! each typed date field against the current schema, and fails when a date field appears
//! in the typed model without a row to check it, so a new date cannot skip the check.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use dpp_domain::schemas::VersionedSchemaRegistry;
use dpp_domain::{BatteryData, ElectronicsData};
use dpp_tests::fixtures::schema_compat_fixture;
use serde_json::{Value, json};

/// Where a date sits in a product group's data: one variant per typed date field the
/// table below can set.
#[derive(Debug, Clone, Copy)]
enum Place {
    /// Battery `placedOnMarketDate`, a `NaiveDate`.
    PlacedOnMarketDate,
    /// Battery `expectedLifetime.putIntoServiceDate`, a `NaiveDate`.
    PutIntoServiceDate,
    /// Battery `manufacturingDate`, a `DateTime<Utc>`.
    ManufacturingDate,
    /// Battery `carbonFootprintDeclaration.review.reviewDate`, a `NaiveDate`.
    ReviewDate,
    /// Battery `usageHistory.operatingConditions[].recordedAt`, a `DateTime<Utc>`.
    OperatingConditionRecordedAt,
    /// Battery `usageHistory.stateOfCharge[].recordedAt`, a `DateTime<Utc>`.
    StateOfChargeRecordedAt,
    /// Battery `stateOfHealth.selfDischargeRateSeries[].recordedAt`, a `DateTime<Utc>`.
    SelfDischargeRecordedAt,
    /// Electronics `firmwareUpdateUntil`, a `DateTime<Utc>`.
    FirmwareUpdateUntil,
}

impl Place {
    fn group(self) -> &'static str {
        match self {
            Self::FirmwareUpdateUntil => "electronics",
            _ => "battery",
        }
    }

    /// Sets `date` at this place in a group's data, creating the object that holds it.
    fn set(self, data: &mut Value, date: &str) {
        let root = data.as_object_mut().expect("a fixture is a JSON object");
        match self {
            Self::PlacedOnMarketDate => {
                root.insert("placedOnMarketDate".to_owned(), json!(date));
            }
            Self::ManufacturingDate => {
                root.insert("manufacturingDate".to_owned(), json!(date));
            }
            Self::FirmwareUpdateUntil => {
                root.insert("firmwareUpdateUntil".to_owned(), json!(date));
            }
            Self::PutIntoServiceDate => {
                root.insert(
                    "expectedLifetime".to_owned(),
                    json!({
                        "energyThroughputKwh": 1.0,
                        "capacityThroughputAh": 1.0,
                        "harmfulEvents": {},
                        "fullEquivalentCycles": 1.0,
                        "putIntoServiceDate": date,
                    }),
                );
            }
            Self::ReviewDate => {
                root.insert(
                    "carbonFootprintDeclaration".to_owned(),
                    json!({ "review": { "reviewDate": date } }),
                );
            }
            Self::OperatingConditionRecordedAt => {
                root.insert(
                    "usageHistory".to_owned(),
                    json!({ "operatingConditions": [{ "recordedAt": date }] }),
                );
            }
            Self::StateOfChargeRecordedAt => {
                root.insert(
                    "usageHistory".to_owned(),
                    json!({ "stateOfCharge": [{ "recordedAt": date, "stateOfChargePct": 50.0 }] }),
                );
            }
            Self::SelfDischargeRecordedAt => {
                root.insert(
                    "stateOfHealth".to_owned(),
                    json!({
                        "parameterSet": "stationaryOrLmt",
                        "remainingCapacityPct": 90.0,
                        "selfDischargeRatePctPerMonth": 1.0,
                        "selfDischargeRateSeries": [
                            { "recordedAt": date, "value": 1.0, "unit": "percentPerMonth" }
                        ],
                    }),
                );
            }
        }
    }
}

/// Each value, and whether both the schema and the typed model should accept it.
const CASES: &[(Place, &str, bool)] = &[
    (Place::OperatingConditionRecordedAt, "yesterday", false),
    (Place::OperatingConditionRecordedAt, "2026-01-01", false),
    (
        Place::OperatingConditionRecordedAt,
        "2026-01-01T00:00:00Z",
        true,
    ),
    (Place::StateOfChargeRecordedAt, "yesterday", false),
    (Place::StateOfChargeRecordedAt, "2026-01-01", false),
    (Place::StateOfChargeRecordedAt, "2026-01-01T00:00:00Z", true),
    (Place::SelfDischargeRecordedAt, "yesterday", false),
    (Place::SelfDischargeRecordedAt, "2026-01-01", false),
    (Place::SelfDischargeRecordedAt, "2026-01-01T00:00:00Z", true),
    (Place::FirmwareUpdateUntil, "2030-12-31", false),
    (Place::FirmwareUpdateUntil, "soon", false),
    (Place::FirmwareUpdateUntil, "2030-12-31T00:00:00Z", true),
    (Place::PlacedOnMarketDate, "2026-02-30", false),
    (Place::PlacedOnMarketDate, "2026-02-28", true),
    (Place::PutIntoServiceDate, "2026-02-30", false),
    (Place::PutIntoServiceDate, "2026-02-28", true),
    (Place::ManufacturingDate, "2026-01-01", false),
    (Place::ManufacturingDate, "2026-01-01T00:00:00Z", true),
    (Place::ReviewDate, "2026-11-31", false),
    (Place::ReviewDate, "2026-11-30T00:00:00Z", false),
    (Place::ReviewDate, "last week", false),
    (Place::ReviewDate, "2026-11-30", true),
];

/// The schema's verdict on `data` as one version of a group's product-group data.
fn schema_verdict(
    registry: &VersionedSchemaRegistry,
    group: &str,
    version: &str,
    data: &Value,
) -> Result<(), String> {
    registry
        .validate_strict(group, version, data)
        .map_err(|errors| format!("{errors:?}"))
}

/// The typed model's verdict on `data` as the group's product-group data.
fn typed_verdict(group: &str, data: &Value) -> Result<(), String> {
    let data = data.clone();
    let result = if group == "battery" {
        serde_json::from_value::<BatteryData>(data).map(|_| ())
    } else {
        serde_json::from_value::<ElectronicsData>(data).map(|_| ())
    };
    result.map_err(|e| e.to_string())
}

fn verdict_word(verdict: &Result<(), String>) -> &'static str {
    if verdict.is_ok() {
        "accepts"
    } else {
        "refuses"
    }
}

#[test]
fn schema_and_typed_data_agree_on_dates() {
    let registry = VersionedSchemaRegistry::new();

    // Each group's fixture is accepted by both, so a refusal below is about the date alone.
    for group in ["battery", "electronics"] {
        let (version, _) = registry.latest(group).expect("the group has a schema");
        let version = version.to_string();
        let fixture = schema_compat_fixture(group, &version);
        assert!(
            schema_verdict(&registry, group, &version, &fixture).is_ok(),
            "{group} v{version}: its own compat fixture is refused by the schema"
        );
        assert!(
            typed_verdict(group, &fixture).is_ok(),
            "{group} v{version}: its own compat fixture is refused by the typed model"
        );
    }

    let mut disagreements = Vec::new();
    for &(place, date, accepted) in CASES {
        let group = place.group();
        let (version, _) = registry.latest(group).expect("the group has a schema");
        let version = version.to_string();
        let mut data = schema_compat_fixture(group, &version);
        place.set(&mut data, date);

        let schema = schema_verdict(&registry, group, &version, &data);
        let typed = typed_verdict(group, &data);
        if schema.is_ok() != accepted || typed.is_ok() != accepted {
            let expected = if accepted { "accept" } else { "refuse" };
            disagreements.push(format!(
                "{group} v{version}, {place:?} = {date:?}: the schema {}, the typed model {}, \
                 and both should {expected} it",
                verdict_word(&schema),
                verdict_word(&typed),
            ));
        }
    }

    assert!(
        disagreements.is_empty(),
        "a document the schema accepts must be readable as the typed data, and a value the \
         typed model refuses must be refused by the schema. These disagree:\n{}",
        disagreements.join("\n")
    );
}

/// The typed date fields, the schema node that governs each, and the format its Rust type
/// requires: `(file under product_group/data, field, group, JSON pointer into the current
/// schema, format)`.
const TYPED_DATES: &[(&str, &str, &str, &str, &str)] = &[
    (
        "battery/data.rs",
        "placed_on_market_date",
        "battery",
        "/properties/placedOnMarketDate",
        "date",
    ),
    (
        "battery/data.rs",
        "manufacturing_date",
        "battery",
        "/properties/manufacturingDate",
        "date-time",
    ),
    (
        "battery/expected_lifetime.rs",
        "put_into_service_date",
        "battery",
        "/properties/expectedLifetime/properties/putIntoServiceDate",
        "date",
    ),
    (
        "battery/environmental_reading.rs",
        "recorded_at",
        "battery",
        "/properties/usageHistory/properties/operatingConditions/items/properties/recordedAt",
        "date-time",
    ),
    (
        "battery/state_of_charge_reading.rs",
        "recorded_at",
        "battery",
        "/properties/usageHistory/properties/stateOfCharge/items/properties/recordedAt",
        "date-time",
    ),
    (
        "battery/carbon_footprint_review.rs",
        "review_date",
        "battery",
        "/properties/carbonFootprintDeclaration/properties/review/properties/reviewDate",
        "date",
    ),
    (
        "battery/self_discharge_reading.rs",
        "recorded_at",
        "battery",
        "/properties/stateOfHealth/oneOf/1/properties/selfDischargeRateSeries/items/properties/recordedAt",
        "date-time",
    ),
    (
        "electronics/data.rs",
        "firmware_update_until",
        "electronics",
        "/properties/firmwareUpdateUntil",
        "date-time",
    ),
];

/// Collects every `.rs` file under `dir`, at any depth.
fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a readable directory") {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The field a source line declares, when the line is `pub name: Type,` and the type is a
/// `NaiveDate` or a `DateTime<...>`.
fn date_field(line: &str) -> Option<&str> {
    let (name, ty) = line.strip_prefix("pub ")?.split_once(':')?;
    let is_field = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    let ty = ty.trim().trim_end_matches(',');
    (is_field && (ty.contains("NaiveDate") || ty.contains("DateTime<"))).then_some(name)
}

/// Every date field the typed product-group data declares, outside test code, as
/// `(file under product_group/data, field)`.
fn typed_date_fields() -> BTreeSet<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../dpp-domain/src/product_group/data");
    let mut files = Vec::new();
    collect_rs_files(&root, &mut files);

    let mut fields = BTreeSet::new();
    for file in files {
        let relative = file
            .strip_prefix(&root)
            .expect("a file under the data directory");
        if relative.components().any(|c| c.as_os_str() == "tests") {
            continue;
        }
        let relative = relative.to_string_lossy().replace('\\', "/");
        let text = fs::read_to_string(&file).expect("a source file is readable");
        for line in text.lines() {
            if let Some(field) = date_field(line.trim()) {
                fields.insert((relative.clone(), field.to_owned()));
            }
        }
    }
    fields
}

#[test]
fn every_typed_date_field_declares_its_format() {
    let registry = VersionedSchemaRegistry::new();
    let mut problems = Vec::new();

    for &(file, field, group, pointer, format) in TYPED_DATES {
        let (version, json) = registry.latest(group).expect("the group has a schema");
        let schema: Value = serde_json::from_str(json).expect("a schema is JSON");
        match schema.pointer(pointer) {
            None => problems.push(format!(
                "{group} v{version} has no node at {pointer}, the place of {file} `{field}`"
            )),
            Some(node) => {
                let declared = node.get("format").and_then(Value::as_str);
                if declared != Some(format) {
                    problems.push(format!(
                        "{group} v{version} {pointer} declares format {declared:?}, but \
                         {file} `{field}` requires {format:?}"
                    ));
                }
            }
        }
    }

    let in_source = typed_date_fields();
    let in_table: BTreeSet<(String, String)> = TYPED_DATES
        .iter()
        .map(|&(file, field, ..)| (file.to_owned(), field.to_owned()))
        .collect();
    for (file, field) in in_source.difference(&in_table) {
        problems.push(format!(
            "{file} declares `{field}` as a date or a timestamp, and no row checks its format: \
             add a row to TYPED_DATES, and declare the format in a new schema version"
        ));
    }
    for (file, field) in in_table.difference(&in_source) {
        problems.push(format!(
            "TYPED_DATES has a row for {file} `{field}`, which the typed model no longer declares \
             as a date: remove the row"
        ));
    }

    assert!(
        problems.is_empty(),
        "a typed date field's schema format must match its Rust type:\n{}",
        problems.join("\n")
    );
}
