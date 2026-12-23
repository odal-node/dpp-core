//! Every compiled plugin, run as a host runs it.
//!
//! The plugins' own tests call the Rust code. These call what is shipped: the
//! component, through the interface, with nothing granted. The documents are the
//! frozen ones of every schema version, so a plugin's declared range is compared
//! with what the plugin does.

use std::path::PathBuf;

use dpp_plugin_traits::PluginRefusal;
use plugin_conformance::bindings::exports::odal::plugin::product_group::{
    Assessment, Context, Metric, PluginError,
};
use plugin_conformance::{FUEL, Plugin, compiled, product_groups, refused_metric, repository};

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
            (version, text)
        })
        .collect();
    assert!(!documents.is_empty(), "no documents in {}", dir.display());
    documents
}

fn context(schema_version: Option<&str>) -> Context {
    Context {
        law_in_force_on: Some("2032-01-31".to_owned()),
        schema_version: schema_version.map(str::to_owned),
        obligation_in_force: true,
    }
}

fn validate(plugin: &Plugin, data: &str, schema_version: Option<&str>) -> Result<(), PluginError> {
    plugin
        .call(|guest, store| guest.call_validate(store, data, &context(schema_version)))
        .expect("validate answers and does not trap")
        .0
}

fn assess(plugin: &Plugin, data: &str) -> (Result<Assessment, PluginError>, u64) {
    plugin
        .assess(data, &context(None))
        .expect("calculate-metrics gives an answer this host takes")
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
    battery["batteryChemistry"] = "NMC".into();
    battery["recycledContentCobaltPct"] = 1.into();
    battery["placedOnMarketDate"] = serde_json::Value::Null;
    let data = battery.to_string();

    let warnings = |law_in_force_on: Option<&str>| -> Vec<(String, String)> {
        let context = Context {
            law_in_force_on: law_in_force_on.map(str::to_owned),
            ..context(None)
        };
        let (assessment, _) = plugin
            .assess(&data, &context)
            .expect("calculate-metrics gives an answer this host takes");
        let warnings = assessment.expect("a valid battery").warnings;
        warnings.into_iter().map(|w| (w.code, w.message)).collect()
    };
    let cobalt = |warnings: &[(String, String)], standing: &str| {
        warnings.iter().any(|(code, message)| {
            code == "battery.recycled_content.cobalt_below_2031_target"
                && message.contains(standing)
        })
    };
    let undated = "battery.recycled_content.market_date_missing";

    assert!(warnings(None).iter().any(|(code, _)| code == undated));
    assert!(cobalt(
        &warnings(Some("2032-01-31")),
        "(binding for this battery)"
    ));
    assert!(cobalt(
        &warnings(Some("2030-06-01")),
        "(not binding for this battery"
    ));
}

/// The SDK sends neither, so no plugin built here shows that the host looks.
#[test]
fn a_repeated_metric_and_one_that_is_no_number_are_refused() {
    let metrics = |stated: &[(&str, f64)]| -> Vec<Metric> {
        let metric = |&(name, value): &(&str, f64)| Metric {
            name: name.to_owned(),
            value,
        };
        stated.iter().map(metric).collect()
    };
    for (stated, refused) in [
        (metrics(&[("a", 1.0), ("b", 1.0)]), None),
        (metrics(&[("a", 1.0), ("b", 1.0), ("a", 2.0)]), Some("a")),
        (metrics(&[("a", 1.0), ("b", f64::NAN)]), Some("b")),
        (metrics(&[("a", f64::INFINITY)]), Some("a")),
    ] {
        assert_eq!(refused_metric(&stated), refused, "{stated:?}");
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

fn store(plugin: &Plugin, data: &str, schema_version: Option<&str>) -> Result<String, PluginError> {
    plugin
        .call(|guest, store| guest.call_generate_passport(store, data, &context(schema_version)))
        .expect("generate-passport answers and does not trap")
        .0
}

/// The context comes beside the data, so none of it is in what is stored.
#[test]
fn the_data_to_store_is_the_data_that_came_in() {
    for group in product_groups() {
        let plugin = load(&group);
        for (version, data) in documents(&group) {
            if plugin.descriptor.check_schema_version(&version).is_err() {
                continue;
            }
            let stored = store(&plugin, &data, Some(&version))
                .unwrap_or_else(|e| panic!("{group} {version}: {e:?}"));
            let json = |text: &str| -> serde_json::Value {
                serde_json::from_str(text).expect("JSON text")
            };
            assert_eq!(json(&stored), json(&data), "{group} {version}");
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
            assert!(matches!(
                store(&plugin, data, None),
                Err(PluginError::InvalidInput(_))
            ));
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
            assert!(store(&plugin, data, None).is_err(), "{group}: {data}");
        }
    }
}
