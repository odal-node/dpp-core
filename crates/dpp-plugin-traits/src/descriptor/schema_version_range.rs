//! A range of schema versions.

/// An inclusive range of schema versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaVersionRange {
    /// The oldest version accepted, e.g. `"1.0.0"`.
    pub min_version: String,
    /// The newest version accepted, e.g. `"1.1.0"`.
    pub max_version: String,
}

impl SchemaVersionRange {
    /// Whether `version` is inside the range, compared as semantic versions.
    ///
    /// Text that is not a semantic version is inside no range, and a range with
    /// such a bound holds nothing. Comparing as text instead would put `1.9.0`
    /// above `1.10.0`.
    #[must_use]
    pub fn contains(&self, version: &str) -> bool {
        match (
            semver::Version::parse(&self.min_version),
            semver::Version::parse(&self.max_version),
            semver::Version::parse(version),
        ) {
            (Ok(min), Ok(max), Ok(v)) => min <= v && v <= max,
            _ => false,
        }
    }
}

impl std::fmt::Display for SchemaVersionRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} to {}", self.min_version, self.max_version)
    }
}
