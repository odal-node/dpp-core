//! Validation evidence grouped by the signature and its signature time-stamp.

use super::values::JadesValidationValues;

/// Validation values for the JAdES signature and its `sigTst` time-stamp.
///
/// Signature values become `xVals` and `rVals`; time-stamp values become a
/// `tstVD` component immediately after `sigTst`. Empty sets may be used when
/// the corresponding material is already carried elsewhere, but the complete
/// evidence supplied to the augmentation must not be empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JadesLongTermEvidence {
    /// Validation values for the signed JAdES signature.
    pub signature: JadesValidationValues,
    /// Validation values for the signature time-stamp token.
    pub signature_timestamp: JadesValidationValues,
}
