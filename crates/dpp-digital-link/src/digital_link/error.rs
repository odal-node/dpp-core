//! Error type for GS1 Digital Link parsing.

use dpp_domain::GtinError;
use thiserror::Error;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum DigitalLinkError {
    /// The element string has no AI 01 (GTIN). Returned by
    /// `ElementString::to_digital_link`. `DigitalLink::parse` does not return
    /// it: a URI path with no primary key is `MissingPrimaryKey`.
    #[error("element string has no GTIN (AI 01) to build a Digital Link on")]
    MissingGtin,
    /// The URI's path names no GS1 primary key. Returned by
    /// `DigitalLink::parse`, where `MissingGtin` was returned before.
    #[error("URI path names no GS1 primary key, such as '/01/' for a GTIN or '/00/' for an SSCC")]
    MissingPrimaryKey,
    #[error("GTIN must be 8, 12, 13, or 14 digits, got '{0}'")]
    InvalidGtin(String),
    #[error("GTIN check digit invalid for '{gtin}': expected {expected}, got {actual}")]
    InvalidGtinCheckDigit {
        gtin: String,
        expected: u32,
        actual: u32,
    },
    #[error("Application Identifier '{ai}' appears twice, as '{first}' and as '{second}'")]
    ConflictingValues {
        ai: String,
        first: String,
        second: String,
    },
    #[error("URI scheme must be 'http' or 'https', got '{0}'")]
    InvalidScheme(String),
    #[error("'{0}' is not a host a GS1 Digital Link URI can have")]
    InvalidHost(String),
    #[error(
        "'{0}' holds a percent escape that is not '%' and two hexadecimal digits, or does not decode to UTF-8"
    )]
    MalformedPercentEscape(String),
    #[error("'{0}' is not a path segment a GS1 Digital Link URI can have")]
    InvalidPathSegment(String),
    #[error("Unknown Application Identifier '{0}' in URI path")]
    UnknownApplicationIdentifier(String),
    #[error(
        "Qualifiers out of canonical order: '{after}' (order {after_ord}) must not follow '{before}' (order {before_ord})"
    )]
    QualifiersOutOfOrder {
        before: String,
        before_ord: u8,
        after: String,
        after_ord: u8,
    },
    #[error("URI contains more than one '/01/' GTIN (primary key) segment")]
    DuplicatePrimaryKey,
    #[error(
        "Application Identifier '{0}' is a data attribute; a Digital Link path carries only the primary key and its qualifiers, so it belongs in the query string"
    )]
    DataAttributeInPath(String),
    #[error(
        "Qualifiers '{first}' and '{second}' belong to different alternative sequences for primary key '{primary_key}'; GS1 defines no link using both"
    )]
    MixedQualifierSequences {
        primary_key: String,
        first: String,
        second: String,
    },
    #[error("URI has a trailing Application Identifier '{0}' with no value")]
    TrailingUnpairedSegment(String),
    #[error(
        "Application Identifier '{code}' value exceeds its maximum length of {max_len} (got {actual})"
    )]
    ValueTooLong {
        code: String,
        max_len: usize,
        actual: usize,
    },
    #[error(
        "Application Identifier '{code}' value is shorter than its minimum length of {min_len} (got {actual})"
    )]
    ValueTooShort {
        code: String,
        min_len: usize,
        actual: usize,
    },
    #[error(
        "Application Identifier '{code}' value contains {character:?}, which is outside GS1 CSET 82"
    )]
    OutsideCset82 { code: String, character: char },
    #[error(
        "Application Identifier '{code}' value contains {character:?}, which is outside {charset}"
    )]
    OutsideCharset {
        code: String,
        character: char,
        charset: &'static str,
    },
    #[error(
        "Application Identifier '{code}' check digit invalid: expected {expected}, got {actual}"
    )]
    InvalidCheckDigit {
        code: String,
        expected: u8,
        actual: u8,
    },
    #[error(
        "Application Identifier '{code}' value does not begin with the four digits of a GS1 Company Prefix"
    )]
    InvalidCompanyPrefix { code: String },
    #[error(
        "Application Identifier '{code}' check character pair invalid: expected '{expected}', got '{actual}'"
    )]
    InvalidCheckPair {
        code: String,
        expected: String,
        actual: String,
    },
    #[error(
        "Application Identifier '{code}' value must carry a filler digit of 0 where it has another"
    )]
    NonZeroFiller { code: String },
    #[error(
        "Primary key '{primary_key}' cannot stand without its qualifier '{qualifier}', which the path omits"
    )]
    MissingQualifier {
        primary_key: String,
        qualifier: String,
    },
    #[error("Application Identifier '{0}' has an empty value")]
    EmptyValue(String),
    #[error("Application Identifier '{code}' is a dot segment, which URI normalization removes")]
    DotSegmentValue { code: String },
    #[error(
        "Application Identifier '{ai}' requires one of [{required}] to appear in the element string"
    )]
    MissingRequiredApplicationIdentifier { ai: String, required: String },
    #[error(
        "Application Identifier '{ai}' must not be paired with Application Identifier '{excluded}'"
    )]
    MutuallyExclusiveApplicationIdentifiers { ai: String, excluded: String },
}

impl From<GtinError> for DigitalLinkError {
    fn from(e: GtinError) -> Self {
        match e {
            GtinError::InvalidFormat(s) => DigitalLinkError::InvalidGtin(s),
            GtinError::InvalidCheckDigit {
                gtin,
                expected,
                actual,
            } => DigitalLinkError::InvalidGtinCheckDigit {
                gtin,
                expected: u32::from(expected),
                actual: u32::from(actual),
            },
            // Forward-compat: map any future GtinError variant onto the generic
            // invalid-GTIN error, preserving its message.
            other => DigitalLinkError::InvalidGtin(other.to_string()),
        }
    }
}
