//! [`RegistryBasis`] — the tier itself.

use serde::Serialize;

/// What this crate knows a wire detail from.
///
/// 🚨 **Describes this crate's evidence.** Only [`Published`](Self::Published)
/// may be quoted as *the registry specifies*. [`Observed`](Self::Observed) means
/// someone read a value off a real artefact on a real date, which is not the
/// same claim.
///
/// Serialisable so a consumer can publish its own provenance; deliberately not
/// deserialisable, because a basis read off the wire would be a claim about us
/// made by someone else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "basis")]
#[non_exhaustive]
pub enum RegistryBasis {
    /// 📄 Stated by the OpenAPI documents the Commission published for the
    /// registry, or by a technical guide it published beside them.
    ///
    /// The contract a caller is entitled to build against. It can still be
    /// republished, so the date says which publication this is.
    #[serde(rename_all = "camelCase")]
    Published {
        /// ISO-8601 date of the publication.
        ///
        /// A `&'static str` rather than a date type: this is a provenance note
        /// compiled into the binary, and nothing computes with it.
        on: &'static str,
    },
    /// 👁️ Read off an artefact the registry itself publishes, such as its web
    /// interface or its user guide, on the given date.
    ///
    /// One consumer's behaviour on one day. Better evidence than an invention
    /// and still not a specification.
    #[serde(rename_all = "camelCase")]
    Observed {
        /// ISO-8601 date the value was read or last re-confirmed.
        ///
        /// A `&'static str` for the reason [`Published`](Self::Published) gives.
        /// Parsing it would invite arithmetic that implies a precision the
        /// observation does not have.
        on: &'static str,
    },
    /// ⚠️ Nothing behind it. A shape the flow needs in order to be expressible,
    /// which the registry has not published.
    ///
    /// Kept rather than omitted, because a caller has to be able to *name* a
    /// route; the marker is what stops naming it turning into knowing it.
    Assumed,
}

impl RegistryBasis {
    /// Whether anything outside this crate backs the value.
    ///
    /// The question a conformance-claiming test asks, and the reason this type
    /// exists: `false` means the value is ours, and a run that depended on it
    /// demonstrated the crate agreeing with itself.
    #[must_use]
    pub fn is_backed(self) -> bool {
        match self {
            Self::Published { .. } | Self::Observed { .. } => true,
            Self::Assumed => false,
        }
    }

    /// Whether the published specification states the value.
    #[must_use]
    pub fn is_published(self) -> bool {
        matches!(self, Self::Published { .. })
    }

    /// Whether the value was observed rather than specified or invented.
    ///
    /// `false` for a published value too. To ask whether a value is ours, ask
    /// [`is_backed`](Self::is_backed).
    #[must_use]
    pub fn is_observed(self) -> bool {
        matches!(self, Self::Observed { .. })
    }

    /// The publication date, or `None` for a value that is not published.
    #[must_use]
    pub fn published_on(self) -> Option<&'static str> {
        match self {
            Self::Published { on } => Some(on),
            Self::Observed { .. } | Self::Assumed => None,
        }
    }

    /// The observation date, or `None` when nothing was observed.
    #[must_use]
    pub fn observed_on(self) -> Option<&'static str> {
        match self {
            Self::Observed { on } => Some(on),
            Self::Published { .. } | Self::Assumed => None,
        }
    }
}
