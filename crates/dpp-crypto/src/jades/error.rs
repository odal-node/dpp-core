//! Errors returned while constructing and restoring JAdES signatures.

/// Why B-LT validation evidence could not be added.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum JadesValidationError {
    /// The signature was not built by the B-T timestamping path.
    #[error("B-LT validation evidence requires a B-T signature")]
    RequiresSignatureTimestamp,
    /// The signature carries more than one `sigTst`, and the evidence type holds the
    /// validation values of one.
    #[error("B-LT validation evidence supports exactly one signature time-stamp")]
    MultipleSignatureTimestamps,
    /// No new validation values were supplied.
    #[error("B-LT validation evidence contains no values")]
    EmptyEvidence,
    /// A certificate, CRL, or OCSP response was empty.
    #[error("B-LT validation evidence contains an empty DER value")]
    EmptyValue,
    /// Flattened JWS JSON Serialization could not be encoded.
    #[error("JWS JSON Serialization failed: {0}")]
    Serialization(#[source] serde_json::Error),
}

/// Why a serialized JAdES signature could not be restored for further augmentation.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum JadesRestoreError {
    /// The input is not flattened JWS JSON Serialization or is not well formed.
    #[error("flattened JWS JSON Serialization is malformed or unsupported")]
    InvalidSerialization,
    /// The payload or signature segment is not canonical Base64url.
    #[error("the JWS payload or signature segment is not canonical Base64url")]
    InvalidSegmentEncoding,
    /// The protected header carries a parameter that changes how the archive time-stamp
    /// input is built, and this crate builds it for an attached, base64url payload only.
    ///
    /// `sigD` (a detached or indirectly signed payload), `b64` other than `true`, and
    /// `crit` each alter the first steps of ETSI TS 119 182-1 clause 5.3.6.2.3. Renewing
    /// such a signature here would time-stamp bytes a validator does not reconstruct.
    #[error("the protected header parameter {name:?} is not supported when augmenting a signature")]
    UnsupportedProtectedParameter {
        /// The protected header parameter.
        name: String,
    },
    /// The unprotected JWS header has no `etsiU` component array.
    #[error("the flattened JWS has no etsiU component array")]
    MissingEtsiU,
    /// The unprotected JWS header contains parameters this type cannot preserve.
    #[error("the unprotected JWS header contains unsupported parameters")]
    UnsupportedUnprotectedParameter,
    /// The `etsiU` array is empty or is not an array.
    #[error("the etsiU value must be a non-empty array")]
    InvalidEtsiU,
    /// The `etsiU` array mixes clear JSON and Base64url components.
    #[error("etsiU components mix clear JSON and Base64url encodings")]
    MixedEtsiUEncoding,
    /// A Base64url component cannot be decoded as JSON.
    #[error("invalid Base64url-encoded etsiU component at index {index}")]
    InvalidEtsiUEncoding {
        /// Zero-based index of the invalid component.
        index: usize,
    },
    /// An `etsiU` component is not a one-property JSON object.
    #[error("etsiU component at index {index} is not a one-property object")]
    InvalidEtsiUComponent {
        /// Zero-based index of the invalid component.
        index: usize,
    },
    /// A component that ETSI TS 119 182-1 Table 1 forbids at B-LT and B-LTA is present.
    ///
    /// `xRefs`, `axRefs`, `rRefs`, `arRefs`, `sigRTst` and `rfsTst` carry references to
    /// validation material rather than the material itself. At B-T they are discouraged
    /// because they make a higher level unreachable; at B-LT and B-LTA they are forbidden.
    #[error(
        "etsiU component {name:?} at index {index} is not allowed in a B-LT or B-LTA signature"
    )]
    ForbiddenComponent {
        /// Zero-based index of the component.
        index: usize,
        /// The component name.
        name: &'static str,
    },
    /// A component that Table 1 allows at most once appears more than once.
    #[error("etsiU component {name:?} appears more than once")]
    DuplicateComponent {
        /// The component name.
        name: &'static str,
    },
    /// A `sigTst` or `arcTst` is not a well-formed RFC 3161 time-stamp container.
    ///
    /// A container needs a non-empty `tstTokens` array whose items carry a base64
    /// `val` holding a `TimeStampToken` and no `type`, `encoding` or `specRef` member,
    /// which ETSI TS 119 182-1 clause 5.4.3.3 reserves for other token formats. A
    /// `sigTst` holds exactly one token (Table 1, requirement c).
    #[error("etsiU {name:?} component at index {index} is not a well-formed RFC 3161 container")]
    InvalidTimestampContainer {
        /// Zero-based index of the component.
        index: usize,
        /// The component name.
        name: &'static str,
    },
    /// A time-stamp container's `canonAlg` contradicts how the array is incorporated.
    ///
    /// With clear JSON incorporation every container except `sigTst` names its
    /// canonicalization algorithm; with Base64url incorporation none does (clause 5.3.1).
    #[error("etsiU {name:?} component at index {index} has the wrong canonAlg for its encoding")]
    InconsistentCanonicalization {
        /// Zero-based index of the component.
        index: usize,
        /// The component name.
        name: &'static str,
    },
    /// The signature carries no `sigTst`, so it is not a B-T signature or above.
    #[error("the signature has no signature time-stamp")]
    MissingSignatureTimestamp,
    /// The components do not carry the required B-T, B-LT and B-LTA stages.
    #[error("the signature does not contain a restorable B-LTA archive")]
    NotArchived,
}
