//! A plugin author's implementation, called the way a host calls the component.

use dpp_plugin_traits::{
    DppProductGroupPlugin, METRIC_CO2E_SCORE, PluginComplianceStatus, PluginContext, PluginError,
    PluginFinding, PluginIdentity, PluginInput, PluginResult, SchemaVersionRange,
};
use serde_json::{Value, json};

use crate::component::ExportedPlugin;
use crate::component::bindings::exports::odal::plugin::product_group::{
    ComplianceStatus, Context, Guest, PluginError as WireError,
};
use crate::validate::{Validator, num};

/// Accepts data that has `ok`, and reports what it was given.
#[derive(Default)]
struct SamplePlugin;

impl DppProductGroupPlugin for SamplePlugin {
    fn plugin_identity(&self) -> PluginIdentity {
        PluginIdentity {
            product_group: "sample",
            name: "Sample",
            version: "0.1.0",
            description: "Reports what it was given",
            license: "EUPL-1.2",
            author: "Example GmbH",
            homepage: None,
        }
    }

    fn schema_version_range(&self) -> SchemaVersionRange {
        SchemaVersionRange {
            min_version: "1.0.0".into(),
            max_version: "1.2.0".into(),
        }
    }

    fn validate_input(&self, input: &PluginInput, _: &PluginContext) -> Result<(), PluginError> {
        Validator::new(input).require_bool("ok").finish()
    }

    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        self.validate_input(input, context)?;
        let mut result = PluginResult::new(PluginComplianceStatus::NonCompliant)
            .maybe_metric(METRIC_CO2E_SCORE, num(input, "co2e"))
            .with_extra(json!({ "context": format!("{context:?}") }))
            .with_violation(PluginFinding::new("sample.v", "/a", "a violation"))
            .with_warning(PluginFinding::new("sample.w", "/b", "a warning"));
        if input.get("overflow").is_some() {
            result.metrics.insert("overflow".into(), f64::INFINITY);
        }
        Ok(result)
    }

    fn generate_passport(
        &self,
        input: PluginInput,
        context: &PluginContext,
    ) -> Result<Value, PluginError> {
        self.validate_input(&input, context)?;
        Ok(input)
    }
}

// The macro has to expand for the machine an author tests on, not only for Wasm.
crate::export_plugin!(SamplePlugin);

type Sample = ExportedPlugin<SamplePlugin>;

fn context() -> Context {
    Context {
        law_in_force_on: Some("2032-01-31".into()),
        schema_version: Some("1.1.0".into()),
        obligation_in_force: true,
    }
}

#[test]
fn describe_says_what_the_plugin_says_and_adds_nothing() {
    let descriptor = Sample::describe();
    assert_eq!(descriptor.product_group, "sample");
    assert_eq!(descriptor.license, "EUPL-1.2");
    assert_eq!(descriptor.author, "Example GmbH");
    assert_eq!(descriptor.homepage, None);
    assert_eq!(descriptor.schemas.len(), 1);
    assert_eq!(descriptor.schemas[0].min_version, "1.0.0");
    assert_eq!(descriptor.schemas[0].max_version, "1.2.0");
}

#[test]
fn an_assessment_reaches_the_host_whole() {
    let data = json!({ "ok": true, "co2e": 42.5 }).to_string();
    let assessment = Sample::calculate_metrics(data, context()).expect("valid data");

    assert_eq!(assessment.status, ComplianceStatus::NonCompliant);
    let metrics: Vec<_> = assessment
        .metrics
        .iter()
        .map(|m| (m.name.as_str(), m.value))
        .collect();
    assert_eq!(metrics, [(METRIC_CO2E_SCORE, 42.5)]);
    assert_eq!(assessment.violations[0].code, "sample.v");
    assert_eq!(assessment.violations[0].field, "/a");
    assert_eq!(assessment.warnings[0].message, "a warning");
}

/// The plugin saw the whole context, and saw it beside the data.
#[test]
fn the_context_reaches_the_plugin_and_not_the_data() {
    let data = json!({ "ok": true }).to_string();
    let extra = Sample::calculate_metrics(data.clone(), context())
        .expect("valid data")
        .extra
        .expect("the sample reports its context");
    let expected = PluginContext {
        law_in_force_on: Some("2032-01-31".into()),
        schema_version: Some("1.1.0".into()),
        obligation_in_force: true,
    };
    let extra: Value = serde_json::from_str(&extra).expect("extra is JSON text");
    assert_eq!(extra["context"], format!("{expected:?}"));

    assert_eq!(
        Sample::generate_passport(data.clone(), context()).unwrap(),
        data
    );
}

#[test]
fn a_refused_field_reaches_the_host_with_its_code() {
    type Call = fn(String, Context) -> Result<(), WireError>;
    let calls: [Call; 3] = [
        Sample::validate,
        |data, context| Sample::calculate_metrics(data, context).map(drop),
        |data, context| Sample::generate_passport(data, context).map(drop),
    ];
    for call in calls {
        assert!(call(json!({ "ok": true }).to_string(), context()).is_ok());
        let Err(WireError::ValidationErrors(errors)) = call("{}".into(), context()) else {
            panic!("data without `ok` was accepted");
        };
        assert_eq!(errors[0].field, "/ok");
        assert_eq!(errors[0].code, "missing");
    }
}

#[test]
fn text_that_is_not_json_is_an_unreadable_input() {
    for data in ["", "{", "not json", &"[".repeat(5000)] {
        assert!(
            matches!(
                Sample::validate(data.into(), context()),
                Err(WireError::InvalidInput(_))
            ),
            "{data:.20}"
        );
    }
}

#[test]
fn a_date_that_cannot_be_read_is_refused_and_an_unknown_one_is_not() {
    let validate = |date: Option<&str>| {
        let context = Context {
            law_in_force_on: date.map(str::to_owned),
            ..context()
        };
        Sample::validate(json!({ "ok": true }).to_string(), context)
    };
    assert!(validate(None).is_ok());
    assert!(validate(Some("2032-02-29")).is_ok());
    for date in ["", "2032-13-01", "01/02/2032", "2032-01-31T00:00:00Z"] {
        let Err(WireError::InvalidInput(why)) = validate(Some(date)) else {
            panic!("'{date}' was accepted");
        };
        assert!(why.contains("law-in-force-on"), "{why}");
    }
}

/// A host asks which versions a plugin accepts. The plugin holds to its answer
/// when a host does not ask.
#[test]
fn data_in_a_schema_version_the_plugin_does_not_declare_is_refused() {
    let validate = |version: Option<&str>| {
        let context = Context {
            schema_version: version.map(str::to_owned),
            ..context()
        };
        Sample::validate(json!({ "ok": true }).to_string(), context)
    };
    assert!(validate(None).is_ok());
    assert!(validate(Some("1.2.0")).is_ok());
    let Err(WireError::UnsupportedSchemaVersion(why)) = validate(Some("2.0.0")) else {
        panic!("2.0.0 was accepted");
    };
    assert_eq!(
        why,
        "the plugin accepts schema versions 1.0.0 to 1.2.0, not 2.0.0"
    );
}

#[test]
fn a_metric_that_is_not_finite_fails_the_call_and_is_named() {
    let data = json!({ "ok": true, "overflow": 1 }).to_string();
    let Err(WireError::Internal(why)) = Sample::calculate_metrics(data, context()) else {
        panic!("an infinite metric reached the host");
    };
    assert_eq!(why, "metric 'overflow' is not a finite number");
}
