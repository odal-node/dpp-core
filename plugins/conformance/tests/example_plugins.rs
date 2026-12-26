//! The example plugins, compiled and run as a host runs them.
//!
//! An example that is not run goes stale, and whoever copies it finds out first.

use dpp_domain::{ProductGroupData, validate_product_group_data};
use plugin_conformance::bindings::exports::odal::plugin::product_group::{
    ComplianceStatus, Context,
};
use plugin_conformance::{Plugin, repository};

#[test]
fn the_furniture_example_answers_as_its_readme_says() {
    let file =
        repository().join("plugins/target/wasm32-unknown-unknown/release/example_furniture.wasm");
    let plugin = Plugin::load(&file, "furniture").expect("a host may run it");
    let chair = repository().join("plugins/examples/example-furniture/chair.json");
    let chair = std::fs::read_to_string(chair).expect("the chair");

    // The chair is one a passport can hold.
    let data: ProductGroupData = serde_json::from_str(&chair).expect("furniture data");
    validate_product_group_data(&data).expect("the schema takes it");

    let context = Context {
        law_in_force_on: None,
        schema_version: None,
    };
    let (answer, _) = plugin.assess(&chair, &context).expect("an answer");
    let assessment = answer.expect("the plugin takes the data");
    assert_eq!(assessment.status, ComplianceStatus::NotAssessed);
    let warnings: Vec<_> = assessment.warnings.iter().map(|w| &w.message).collect();
    let readme = include_str!("../../examples/example-furniture/README.md");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(readme.contains(warnings[0]), "{warnings:?}");
}
