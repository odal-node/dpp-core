//! The media types a passport can be served as.

use serde::{Deserialize, Serialize};

/// Media types relevant to DPP content negotiation.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DppMediaType {
    /// `application/json` — raw DPP JSON data.
    Json,
    /// `application/ld+json` — JSON-LD representation with context.
    JsonLd,
    /// `text/html` — human-readable product information page.
    Html,
    /// `application/pdf` — PDF version of the DPP.
    Pdf,
    /// `application/cbor` — compact binary representation.
    Cbor,
    /// Custom media type.
    Custom(String),
}

impl DppMediaType {
    /// Parse from a MIME type string.
    ///
    /// Parameters such as `; charset=utf-8` are left out, and the type is read in
    /// either case: RFC 9110 §8.3.1 makes type and subtype case-insensitive. A
    /// [`Custom`](Self::Custom) type is kept in lower case, so two spellings of one
    /// type are equal.
    pub fn parse(s: &str) -> Self {
        let base = s.split(';').next().unwrap_or(s).trim().to_ascii_lowercase();
        match base.as_str() {
            "application/json" => Self::Json,
            "application/ld+json" => Self::JsonLd,
            "text/html" => Self::Html,
            "application/pdf" => Self::Pdf,
            "application/cbor" => Self::Cbor,
            _ => Self::Custom(base),
        }
    }

    /// Return the MIME type string.
    pub fn as_mime(&self) -> &str {
        match self {
            Self::Json => "application/json",
            Self::JsonLd => "application/ld+json",
            Self::Html => "text/html",
            Self::Pdf => "application/pdf",
            Self::Cbor => "application/cbor",
            Self::Custom(s) => s.as_str(),
        }
    }
}
