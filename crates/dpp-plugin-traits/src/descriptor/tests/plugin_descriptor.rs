//! What a descriptor lets a host decide.

use super::super::*;
use crate::error::PluginRefusal;

fn descriptor(schemas: &[(&str, &str)]) -> PluginDescriptor {
    PluginDescriptor {
        product_group: "textile".into(),
        name: "Textile".into(),
        version: "0.1.0".into(),
        description: "Validates textile data".into(),
        license: "Apache-2.0".into(),
        author: "Example GmbH".into(),
        homepage: None,
        schemas: schemas
            .iter()
            .map(|(min, max)| SchemaVersionRange {
                min_version: (*min).into(),
                max_version: (*max).into(),
            })
            .collect(),
    }
}

#[test]
fn a_plugin_serves_the_product_group_it_names_and_no_other() {
    let plugin = descriptor(&[]);
    assert_eq!(plugin.check_product_group("textile"), Ok(()));
    assert_eq!(
        plugin
            .check_product_group("battery")
            .unwrap_err()
            .to_string(),
        "the plugin serves `textile`, not `battery`"
    );
    assert!(plugin.check_product_group("Textile").is_err());
}

#[test]
fn a_schema_version_is_accepted_inside_a_range_bounds_included() {
    let plugin = descriptor(&[("1.0.0", "1.10.0"), ("3.0.0", "3.0.0")]);
    // "1.10.0" sorts below "1.2.0" as text, and above it as a version.
    for version in ["1.0.0", "1.9.0", "1.10.0", "3.0.0"] {
        assert_eq!(plugin.check_schema_version(version), Ok(()), "{version}");
    }
    for version in ["0.9.0", "1.11.0", "2.0.0", "3.0.1", "", "1.0", "latest"] {
        assert!(plugin.check_schema_version(version).is_err(), "{version}");
    }
}

#[test]
fn a_refusal_names_what_was_asked_for_and_what_is_accepted() {
    assert_eq!(
        descriptor(&[("1.0.0", "1.2.0"), ("2.0.0", "2.1.0")])
            .check_schema_version("1.3.0")
            .unwrap_err()
            .to_string(),
        "the plugin accepts schema versions 1.0.0 to 1.2.0, 2.0.0 to 2.1.0, not 1.3.0"
    );
}

/// A plugin that says nothing about schemas has not said that it takes them all.
#[test]
fn a_plugin_that_declares_no_range_accepts_nothing() {
    assert_eq!(
        descriptor(&[]).check_schema_version("1.0.0"),
        Err(PluginRefusal::SchemaVersion {
            requested: "1.0.0".into(),
            accepted: vec![],
        })
    );
}

#[test]
fn a_range_with_a_bound_that_is_not_a_version_holds_nothing() {
    for (min, max) in [("1.0", "1.10.0"), ("1.0.0", "x"), ("1.2.0", "1.0.0")] {
        assert!(
            descriptor(&[(min, max)])
                .check_schema_version("1.1.0")
                .is_err(),
            "{min} to {max}"
        );
    }
}
