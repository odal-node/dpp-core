//! The results a plugin returns: a status, metrics and findings.

use std::collections::BTreeMap;

/// Typed compliance determination returned by a plugin.
///
/// The same five answers as `dpp_domain::compliance::ComplianceStatus`, so a host
/// maps one enum to the other and never parses a string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginComplianceStatus {
    Compliant,
    NonCompliant,
    NotAssessed,
    PassthroughNoValidation,
    NotImplemented,
}

/// Well-known metric key for CO₂e score (kg CO₂e per functional unit).
pub const METRIC_CO2E_SCORE: &str = "co2e_score";
/// Well-known metric key for the repairability index (0.0–10.0; non-regulatory
/// heuristic, not EN 45554 / EU 2023/1669).
pub const METRIC_REPAIRABILITY_INDEX: &str = "repairability_index";
/// Well-known metric key for recycled content percentage (0.0–100.0).
pub const METRIC_RECYCLED_CONTENT_PCT: &str = "recycled_content_pct";

/// A single determination finding emitted by a plugin's `calculate_metrics`.
///
/// Findings split into [`PluginResult::violations`] (binding — the host blocks
/// publish for an in-force product group) and [`PluginResult::warnings`]
/// (advisory/experimental — surfaced, never blocks). The vec encodes severity,
/// so there is no separate severity field. Maps 1:1 onto the host's
/// `ComplianceFinding`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginFinding {
    /// Stable machine-readable code, e.g. `"battery.recycled_content.cobalt_below_2031"`.
    pub code: String,
    /// JSON-pointer-style field locator (e.g. `"/recycledContentCobaltPct"`), or
    /// empty when the finding is not tied to a single field.
    pub field: String,
    /// Human-readable explanation.
    pub message: String,
}

impl PluginFinding {
    /// Construct a finding from its code, field locator, and message.
    pub fn new(
        code: impl Into<String>,
        field: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            field: field.into(),
            message: message.into(),
        }
    }
}

/// Compliance result returned by the plugin.
///
/// `metrics` is a product group-extensible map of named numeric values. Use the
/// `METRIC_*` constants for the three well-known fields; plugins may add
/// product group-specific keys (`"water_use_litres"`, `"pef_score"`, …).
///
/// ## Aligning with `ComplianceResult` on the host
///
/// ```text
/// co2e_score           ← metrics["co2e_score"]
/// repairability_index  ← metrics["repairability_index"]
/// recycled_content_pct ← metrics["recycled_content_pct"]
/// compliance_status    ← PluginComplianceStatus → ComplianceStatus (typed map)
/// violations/warnings  ← PluginFinding → ComplianceFinding (host blocks on violations)
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PluginResult {
    /// Typed compliance determination.
    ///
    /// `NonCompliant` when there is a violation, and only then:
    /// [`Self::status_matches_violations`].
    pub compliance_status: PluginComplianceStatus,
    /// ProductGroup-extensible metrics, by name.
    ///
    /// Every value has to be finite. [`Self::non_finite_metric`] names one that is
    /// not, and a result that holds one is refused on both sides of the contract.
    pub metrics: BTreeMap<String, f64>,
    /// Non-numeric product group-specific data (free-form).
    pub extra: Option<serde_json::Value>,
    /// Binding findings — the host blocks publish for an in-force product group. Empty
    /// for passthrough / not-assessed determinations.
    pub violations: Vec<PluginFinding>,
    /// Advisory / experimental findings — surfaced but never block publish (e.g.
    /// recycled-content thresholds that are not yet in force).
    pub warnings: Vec<PluginFinding>,
}

impl PluginResult {
    /// Construct a result carrying only a compliance status.
    pub fn new(status: PluginComplianceStatus) -> Self {
        Self {
            compliance_status: status,
            metrics: BTreeMap::new(),
            extra: None,
            violations: Vec::new(),
            warnings: Vec::new(),
        }
    }

    /// Insert a metric.
    ///
    /// A value that is not finite is kept, and the call then fails with the metric's
    /// name. Leaving it out would pass a broken calculation off as a metric that does
    /// not apply.
    pub fn with_metric(mut self, key: &str, value: f64) -> Self {
        self.metrics.insert(key.to_owned(), value);
        self
    }

    /// Insert a metric when there is a value, as [`Self::with_metric`] does.
    pub fn maybe_metric(self, key: &str, value: Option<f64>) -> Self {
        match value {
            Some(value) => self.with_metric(key, value),
            None => self,
        }
    }

    /// Attach free-form non-numeric extra data.
    pub fn with_extra(mut self, extra: serde_json::Value) -> Self {
        self.extra = Some(extra);
        self
    }

    /// Append a binding violation (host blocks publish for an in-force product group).
    pub fn with_violation(mut self, finding: PluginFinding) -> Self {
        self.violations.push(finding);
        self
    }

    /// Append an advisory warning (surfaced, never blocks publish).
    pub fn with_warning(mut self, finding: PluginFinding) -> Self {
        self.warnings.push(finding);
        self
    }

    /// The name of a metric whose value is not finite, if there is one.
    ///
    /// The SDK asks before it sends a result, and a host asks again, because it also
    /// runs plugins it did not build.
    #[must_use]
    pub fn non_finite_metric(&self) -> Option<&str> {
        self.metrics
            .iter()
            .find(|(_, value)| !value.is_finite())
            .map(|(name, _)| name.as_str())
    }

    /// Whether the status and the violations say the same: a product is non-compliant
    /// when a violation is named, and only then.
    ///
    /// A verdict without one cannot be acted on or contested, and a host that gates on
    /// violations would let it through. Asked on both sides, as
    /// [`Self::non_finite_metric`] is.
    #[must_use]
    pub fn status_matches_violations(&self) -> bool {
        let non_compliant = self.compliance_status == PluginComplianceStatus::NonCompliant;
        non_compliant != self.violations.is_empty()
    }

    // ── Convenience accessors for the three well-known metrics ──────────────

    pub fn co2e_score(&self) -> Option<f64> {
        self.metrics.get(METRIC_CO2E_SCORE).copied()
    }

    pub fn repairability_index(&self) -> Option<f64> {
        self.metrics.get(METRIC_REPAIRABILITY_INDEX).copied()
    }

    pub fn recycled_content_pct(&self) -> Option<f64> {
        self.metrics.get(METRIC_RECYCLED_CONTENT_PCT).copied()
    }
}
