//! From the types an author writes with to the ones the contract declares.
//!
//! Every `match` and every struct pattern names all there is, so a field added on one
//! side alone, or a variant added in Rust alone, does not compile. A variant added in the
//! interface alone does: nothing here would ever send it.

use dpp_plugin_traits as traits;

use super::bindings::exports::odal::plugin::product_group as wire;

impl From<traits::PluginDescriptor> for wire::Descriptor {
    fn from(descriptor: traits::PluginDescriptor) -> Self {
        let traits::PluginDescriptor {
            product_group,
            name,
            version,
            description,
            license,
            author,
            homepage,
            schemas,
        } = descriptor;
        Self {
            product_group,
            name,
            version,
            description,
            license,
            author,
            homepage,
            schemas: schemas.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<traits::SchemaVersionRange> for wire::SchemaRange {
    fn from(range: traits::SchemaVersionRange) -> Self {
        let traits::SchemaVersionRange {
            min_version,
            max_version,
        } = range;
        Self {
            min_version,
            max_version,
        }
    }
}

impl From<traits::PluginComplianceStatus> for wire::ComplianceStatus {
    fn from(status: traits::PluginComplianceStatus) -> Self {
        use traits::PluginComplianceStatus as From;
        match status {
            From::Compliant => Self::Compliant,
            From::NonCompliant => Self::NonCompliant,
            From::NotAssessed => Self::NotAssessed,
            From::PassthroughNoValidation => Self::PassthroughNoValidation,
            From::NotImplemented => Self::NotImplemented,
        }
    }
}

impl From<traits::PluginFinding> for wire::Finding {
    fn from(finding: traits::PluginFinding) -> Self {
        let traits::PluginFinding {
            code,
            field,
            message,
        } = finding;
        Self {
            code,
            field,
            message,
        }
    }
}

impl From<traits::PluginFieldError> for wire::FieldError {
    fn from(error: traits::PluginFieldError) -> Self {
        let traits::PluginFieldError {
            field,
            code,
            message,
        } = error;
        Self {
            field,
            code,
            message,
        }
    }
}

impl From<traits::PluginError> for wire::PluginError {
    fn from(error: traits::PluginError) -> Self {
        use traits::PluginError as From;
        match error {
            From::InvalidInput(why) => Self::InvalidInput(why),
            From::ValidationErrors(errors) => {
                Self::ValidationErrors(errors.into_iter().map(Into::into).collect())
            }
            From::Calculation(why) => Self::Calculation(why),
            From::UnsupportedSchemaVersion(why) => Self::UnsupportedSchemaVersion(why),
            From::Internal(why) => Self::Internal(why),
        }
    }
}

/// Refuses a metric that is not finite, because the contract carries any `f64` and a
/// reader takes a number for one that was computed, and a status that its violations
/// do not bear out.
impl TryFrom<traits::PluginResult> for wire::Assessment {
    type Error = traits::PluginError;

    fn try_from(result: traits::PluginResult) -> Result<Self, Self::Error> {
        if let Some(name) = result.non_finite_metric() {
            return Err(traits::PluginError::Internal(format!(
                "metric '{name}' is not a finite number"
            )));
        }
        if !result.status_matches_violations() {
            return Err(traits::PluginError::Internal(format!(
                "the status is {:?} and {} violations are named; a product is NonCompliant when \
                 there is a violation, and only then",
                result.compliance_status,
                result.violations.len()
            )));
        }
        let traits::PluginResult {
            compliance_status,
            metrics,
            extra,
            violations,
            warnings,
        } = result;
        Ok(Self {
            status: compliance_status.into(),
            metrics: metrics
                .into_iter()
                .map(|(name, value)| wire::Metric { name, value })
                .collect(),
            violations: violations.into_iter().map(Into::into).collect(),
            warnings: warnings.into_iter().map(Into::into).collect(),
            extra: extra.map(|value| value.to_string()),
        })
    }
}

impl From<wire::Context> for traits::PluginContext {
    fn from(context: wire::Context) -> Self {
        let wire::Context {
            law_in_force_on,
            schema_version,
        } = context;
        Self {
            law_in_force_on,
            schema_version,
        }
    }
}
