//! Every compiled plugin, run as a host runs it.
//!
//! The plugins' own tests call the Rust code. These call what is shipped: the
//! component, through the interface, with nothing granted. The documents are the
//! frozen ones of every schema version, so a plugin's declared range is compared
//! with what the plugin does, and one per product group that states every field.

use std::path::PathBuf;

use dpp_plugin_traits::PluginRefusal;
use plugin_conformance::bindings::exports::odal::plugin::product_group::{
    Assessment, ComplianceStatus, Context, Finding, Metric, PluginError,
};
use plugin_conformance::{FUEL, Plugin, compiled, product_groups, refusal, repository};

fn load(product_group: &str) -> Plugin {
    Plugin::load(&compiled(product_group), product_group)
        .unwrap_or_else(|refusal| panic!("{product_group}: {refusal}"))
}

/// The frozen documents of a product group with their schema versions.
fn documents(product_group: &str) -> Vec<(String, String)> {
    let dir: PathBuf = repository()
        .join("crates/dpp-domain/tests/fixtures/schema-compat")
        .join(product_group);
    let documents: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()))
        .map(|entry| entry.expect("reading a frozen document").path())
        .map(|path| {
            let version = path
                .file_stem()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_prefix('v'))
                .unwrap_or_else(|| panic!("{} names no version", path.display()))
                .to_owned();
            let text = std::fs::read_to_string(&path).expect("a frozen document is text");
            let mut data: serde_json::Value = serde_json::from_str(&text).expect("JSON");
            // The textile documents state a single fibre of 0 %. Every schema allows that,
            // and the rule that shares add up to 100 % does not.
            if let Some(share) = data.pointer_mut("/fibreComposition/0/pct") {
                *share = 100.into();
            }
            (version, data.to_string())
        })
        .collect();
    assert!(!documents.is_empty(), "no documents in {}", dir.display());
    documents
}

/// The document of a product group that states every field, in the newest schema version.
fn full_document(product_group: &str) -> serde_json::Value {
    let file = repository()
        .join("crates/dpp-domain/tests/fixtures/full-documents")
        .join(format!("{product_group}.json"));
    let text = std::fs::read_to_string(&file)
        .unwrap_or_else(|e| panic!("reading {}: {e}", file.display()));
    serde_json::from_str(&text).expect("a full document is JSON")
}

fn context(schema_version: Option<&str>) -> Context {
    Context {
        law_in_force_on: Some("2032-01-31".to_owned()),
        schema_version: schema_version.map(str::to_owned),
    }
}

fn validate(plugin: &Plugin, data: &str, schema_version: Option<&str>) -> Result<(), PluginError> {
    validate_in(plugin, data, &context(schema_version))
}

fn validate_in(plugin: &Plugin, data: &str, context: &Context) -> Result<(), PluginError> {
    plugin
        .call(|guest, store| guest.call_validate(store, data, context))
        .expect("validate answers and does not trap")
        .0
}

fn assess(plugin: &Plugin, data: &str) -> (Result<Assessment, PluginError>, u64) {
    plugin
        .assess(data, &context(None))
        .expect("calculate-metrics gives an answer this host takes")
}

/// What a plugin makes of valid data whose governing date the host states, or does not know.
fn assess_on(plugin: &Plugin, data: &serde_json::Value, placed: Option<&str>) -> Assessment {
    let context = Context {
        law_in_force_on: placed.map(str::to_owned),
        ..context(None)
    };
    plugin
        .assess(&data.to_string(), &context)
        .expect("calculate-metrics gives an answer this host takes")
        .0
        .expect("the data is valid")
}

#[test]
fn a_host_may_run_every_plugin_and_for_its_own_product_group() {
    let groups = product_groups();
    // A loop over a list that came out short passes. Change the number on purpose.
    assert_eq!(groups.len(), 11, "{groups:?}");
    for group in groups {
        let plugin = load(&group);
        let who = &plugin.descriptor;
        for stated in [&who.name, &who.license, &who.author] {
            assert!(!stated.is_empty(), "{group} leaves out who it is");
        }
    }
}

/// A file under the wrong name never sees the data of the product group it is named for.
#[test]
fn a_plugin_is_refused_for_a_product_group_it_does_not_serve() {
    assert_eq!(
        Plugin::load(&compiled("steel"), "toy").err(),
        Some(PluginRefusal::ProductGroup {
            wanted: "toy".to_owned(),
            served: "steel".to_owned(),
        })
    );
}

/// A plugin that declares more than it accepts gets data it refuses, and one that
/// declares less is not given data it could assess.
#[test]
fn a_plugin_accepts_the_schema_versions_it_declares_and_no_others() {
    for group in product_groups() {
        let plugin = load(&group);
        let mut accepted = 0;
        for (version, data) in documents(&group) {
            let taken = validate(&plugin, &data, None);
            if plugin.descriptor.check_schema_version(&version).is_ok() {
                accepted += 1;
                assert!(taken.is_ok(), "{group} {version}: {taken:?}");
                assert!(validate(&plugin, &data, Some(&version)).is_ok());
            } else {
                assert!(
                    taken.is_err(),
                    "{group} accepts {version} and does not declare it"
                );
                assert!(
                    matches!(
                        validate(&plugin, &data, Some(&version)),
                        Err(PluginError::UnsupportedSchemaVersion(_))
                    ),
                    "{group} {version}"
                );
            }
        }
        assert!(accepted > 0, "{group} declares no version there is");
    }
}

/// The date is on the passport and not in the battery's data. The compiled plugin
/// has to see it, or it leaves out the checks that turn on it.
#[test]
fn the_date_a_host_gives_decides_which_law_a_battery_is_assessed_under() {
    let plugin = load("battery");
    let (_, data) = documents("battery")
        .into_iter()
        .find(|(version, _)| plugin.descriptor.schemas[0].max_version == *version)
        .expect("a document in the newest version the plugin declares");
    let mut battery: serde_json::Value = serde_json::from_str(&data).expect("JSON text");
    battery["batteryType"] = "ev".into();
    battery["batteryChemistry"] = serde_json::json!(["lithiumIonNMC"]);
    battery["recycledContentCobaltPct"] = 1.into();
    battery["placedOnMarketDate"] = serde_json::Value::Null;
    let assessed = |law_in_force_on| assess_on(&plugin, &battery, law_in_force_on);
    let names = |findings: &[Finding], code: &str| findings.iter().any(|f| f.code == code);
    let undated = "battery.recycled_content.market_date_missing";
    let cobalt = "battery.recycled_content.cobalt_below_2031_target";

    let unknown = assessed(None);
    assert_eq!(unknown.status, ComplianceStatus::NotAssessed);
    assert!(names(&unknown.warnings, undated));

    let bound = assessed(Some("2032-01-31"));
    assert_eq!(bound.status, ComplianceStatus::NonCompliant);
    assert!(names(&bound.violations, cobalt));

    let earlier = assessed(Some("2030-06-01"));
    assert_eq!(earlier.status, ComplianceStatus::NotAssessed);
    assert!(names(&earlier.warnings, cobalt));
}

/// The frozen documents leave most optional fields out, so a plugin that misreads one
/// passes on all of them. Each figure is looked up in the document it has to come from.
#[test]
fn a_plugin_takes_a_document_with_every_field_and_reports_its_figures() {
    // Product group, metric, field, and what one of the field is in the metric's unit.
    let figures = [
        ("aluminium", "co2e_score", "/co2ePerTonneKg", 1.0),
        (
            "aluminium",
            "recycled_content_pct",
            "/recycledContentPct",
            1.0,
        ),
        ("battery", "co2e_score", "/co2ePerUnitKg", 1.0),
        (
            "construction",
            "co2e_score",
            "/co2ePerFunctionalUnitKg",
            1.0,
        ),
        (
            "construction",
            "recycled_content_pct",
            "/recycledContentPct",
            1.0,
        ),
        ("detergent", "co2e_score", "/co2ePerUnitKg", 1.0),
        ("electronics", "co2e_score", "/co2ePerUnitKg", 1.0),
        (
            "electronics",
            "recycled_content_pct",
            "/recycledContentPct",
            1.0,
        ),
        (
            "electronics",
            "repairability_index",
            "/repairabilityScore/overall",
            1.0,
        ),
        ("furniture", "co2e_score", "/co2ePerUnitKg", 1.0),
        (
            "furniture",
            "recycled_content_pct",
            "/recycledContentPct",
            1.0,
        ),
        (
            "furniture",
            "repairability_index",
            "/repairabilityScore",
            1.0,
        ),
        ("mattress", "co2e_score", "/co2ePerUnitKg", 1.0),
        (
            "mattress",
            "recycled_content_pct",
            "/recycledContentPct",
            1.0,
        ),
        (
            "mattress",
            "repairability_index",
            "/repairabilityScore",
            1.0,
        ),
        // Stated in tonnes, and the metric is in kilograms.
        ("steel", "co2e_score", "/co2ePerTonneSteel", 1000.0),
        (
            "steel",
            "recycled_content_pct",
            "/recycledScrapContentPct",
            1.0,
        ),
        ("textile", "co2e_score", "/carbonFootprintKgCo2e", 1.0),
        (
            "textile",
            "recycled_content_pct",
            "/recycledContentPct",
            1.0,
        ),
        ("textile", "repairability_index", "/repairScore", 1.0),
        ("tyre", "co2e_score", "/co2ePerTyreKg", 1.0),
        ("tyre", "recycled_content_pct", "/recycledRubberPct", 1.0),
    ];
    for group in product_groups() {
        let plugin = load(&group);
        let document = full_document(&group);
        let mut reported: Vec<(String, f64)> = assess_on(&plugin, &document, None)
            .metrics
            .into_iter()
            .map(|metric| (metric.name, metric.value))
            .collect();
        reported.sort_by(|a, b| a.0.cmp(&b.0));
        let expected: Vec<(String, f64)> = figures
            .iter()
            .filter(|(of, ..)| *of == group)
            .map(|(_, name, field, unit)| {
                let stated = document.pointer(field).and_then(|value| value.as_f64());
                let stated = stated.unwrap_or_else(|| panic!("{group} states no {field}"));
                ((*name).to_owned(), stated * unit)
            })
            .collect();
        assert_eq!(reported, expected, "{group}");

        // A figure nobody declared is not reported, and never as a zero.
        for (_, name, field, _) in figures.iter().filter(|(of, ..)| *of == group) {
            let mut without = document.clone();
            let member = field.split('/').nth(1).expect("a pointer to a member");
            without.as_object_mut().expect("an object").remove(member);
            let undated = Context {
                law_in_force_on: None,
                ..context(None)
            };
            if validate_in(&plugin, &without.to_string(), &undated).is_err() {
                continue;
            }
            let metrics = assess_on(&plugin, &without, None).metrics;
            assert!(metrics.iter().all(|m| m.name != *name), "{group} {field}");
        }
    }
}

/// A plugin that takes a value its schema refuses is satisfied with data the passport
/// cannot carry. Each value a schema lists is one the plugin takes, and no other is.
#[test]
fn a_plugin_takes_the_values_its_schema_lists_and_no_others() {
    let mut compared = 0;
    for group in product_groups() {
        let plugin = load(&group);
        let version = plugin.descriptor.schemas[0].max_version.to_string();
        let file = repository().join(format!("crates/dpp-domain/schemas/{group}/v{version}.json"));
        let schema: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&file).expect("the schema"))
                .expect("a schema is JSON");
        let required = schema["required"].as_array().expect("required members");
        // The full documents state their own dates, so this host states none.
        let undated = Context {
            law_in_force_on: None,
            ..context(None)
        };
        for name in required.iter().filter_map(|name| name.as_str()) {
            let Some(listed) = schema["properties"][name]["enum"].as_array() else {
                continue;
            };
            let mut document = full_document(&group);
            for value in listed {
                document[name] = value.clone();
                let taken = validate_in(&plugin, &document.to_string(), &undated);
                assert!(taken.is_ok(), "{group} {name} {value}: {taken:?}");
            }
            document[name] = "banana".into();
            let taken = validate_in(&plugin, &document.to_string(), &undated);
            assert!(taken.is_err(), "{group} accepts {name} \"banana\"");
            compared += 1;
        }
    }
    assert!(compared > 10, "{compared} members have a list of values");
}

/// A plugin says that a product breaks the law only where a law says so and governs that
/// product. Elsewhere bad figures are figures, and what a person should look at is a warning.
#[test]
fn only_a_law_that_governs_the_product_makes_it_non_compliant() {
    use ComplianceStatus::{NonCompliant, NotAssessed};
    let after_all = Some("2040-01-01");
    for (group, field, value, placed, status, warnings) in [
        (
            "aluminium",
            "/co2ePerTonneKg",
            "90000",
            after_all,
            NotAssessed,
            0,
        ),
        (
            "steel",
            "/co2ePerTonneSteel",
            "90",
            after_all,
            NotAssessed,
            0,
        ),
        (
            "electronics",
            "/energyEfficiencyClass",
            "\"G\"",
            after_all,
            NotAssessed,
            0,
        ),
        (
            "electronics",
            "/repairabilityScore/overall",
            "0",
            after_all,
            NotAssessed,
            0,
        ),
        ("textile", "/repairScore", "0", after_all, NotAssessed, 0),
        // Disinfectants are exempt, and the data does not say whether this is one.
        (
            "detergent",
            "/surfactants/0/biodegradable",
            "false",
            after_all,
            NotAssessed,
            1,
        ),
        // Regulation (EU) 2025/2509 applies from 1 August 2030.
        (
            "toy",
            "/ceMarking",
            "false",
            Some("2030-08-01"),
            NonCompliant,
            0,
        ),
        (
            "toy",
            "/ceMarking",
            "false",
            Some("2030-07-31"),
            NotAssessed,
            1,
        ),
        ("toy", "/ceMarking", "false", None, NotAssessed, 1),
    ] {
        let mut document = full_document(group);
        *document.pointer_mut(field).expect("a field that is there") =
            serde_json::from_str(value).expect("JSON text");
        let assessment = assess_on(&load(group), &document, placed);
        assert_eq!(assessment.status, status, "{group} {field} {placed:?}");
        assert_eq!(assessment.warnings.len(), warnings, "{group} {field}");
        for finding in assessment.violations.iter().chain(&assessment.warnings) {
            assert_eq!(finding.field, field, "{group}: {}", finding.code);
        }
    }
}

/// The SDK sends none of these, so no plugin built here shows that the host looks.
#[test]
fn an_assessment_that_contradicts_itself_is_refused() {
    use ComplianceStatus::{Compliant, NonCompliant, NotAssessed};
    let assessment = |status, metrics: &[(&str, f64)], violations: usize| Assessment {
        status,
        metrics: metrics
            .iter()
            .map(|&(name, value)| Metric {
                name: name.to_owned(),
                value,
            })
            .collect(),
        violations: vec![
            Finding {
                code: "code".to_owned(),
                field: String::new(),
                message: "message".to_owned(),
            };
            violations
        ],
        warnings: Vec::new(),
        extra: None,
    };
    for (stated, refused) in [
        (assessment(NotAssessed, &[("a", 1.0), ("b", 1.0)], 0), false),
        (assessment(NonCompliant, &[], 2), false),
        (assessment(NotAssessed, &[("a", 1.0), ("a", 2.0)], 0), true),
        (assessment(NotAssessed, &[("a", f64::NAN)], 0), true),
        (assessment(NotAssessed, &[("a", f64::INFINITY)], 0), true),
        (assessment(NonCompliant, &[], 0), true),
        (assessment(NotAssessed, &[], 1), true),
        (assessment(Compliant, &[], 1), true),
    ] {
        assert_eq!(refusal(&stated).is_some(), refused, "{stated:?}");
    }
}

#[test]
fn an_assessment_is_the_same_each_time_and_uses_little() {
    for group in product_groups() {
        let plugin = load(&group);
        for (version, data) in documents(&group) {
            if plugin.descriptor.check_schema_version(&version).is_err() {
                continue;
            }
            let (first, fuel) = assess(&plugin, &data);
            let (second, again) = assess(&plugin, &data);
            let assessment = first.unwrap_or_else(|e| panic!("{group} {version}: {e:?}"));
            assert_eq!(
                format!("{assessment:?}"),
                format!("{:?}", second.expect("the same data")),
                "{group} {version}"
            );
            assert_eq!(fuel, again, "{group} {version}");
            assert!(fuel < FUEL / 20, "{group} {version} used {fuel}");
        }
    }
}

/// Data a host should never send gets an answer and does not stop the plugin.
#[test]
fn input_that_makes_no_sense_is_refused_and_does_not_trap() {
    let deep = format!("{}{}", "[".repeat(5000), "]".repeat(5000));
    let unreadable = ["", "{", "\u{0}", "{\"a\":1e999}", &deep];
    let not_product_data = [
        "null",
        "[]",
        "0",
        "\"text\"",
        "{}",
        r#"{"productIdentifier":[]}"#,
    ];
    for group in product_groups() {
        let plugin = load(&group);
        for data in unreadable {
            assert!(
                matches!(
                    validate(&plugin, data, None),
                    Err(PluginError::InvalidInput(_))
                ),
                "{group}: {data:.20}"
            );
            let (assessed, _) = assess(&plugin, data);
            assert!(matches!(assessed, Err(PluginError::InvalidInput(_))));
        }
        for data in not_product_data {
            assert!(
                matches!(
                    validate(&plugin, data, None),
                    Err(PluginError::ValidationErrors(_))
                ),
                "{group}: {data}"
            );
            assert!(assess(&plugin, data).0.is_err(), "{group}: {data}");
        }
    }
}
