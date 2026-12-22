//! [`UniqueRegistrationIdentifier`] — the identifier the registry gives a
//! registered passport.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::RegistryValidationError;

/// The identifier the registry generates for a registered passport, IR (EU)
/// 2026/1778 **Art. 8(8)**.
///
/// 📄 **Published** shape, *DPP Registry Service API* 2.0.0: 30 characters,
/// being `URI-`, five hyphen-separated groups of four, a hyphen and one more
/// character, each from `A` to `Z` or `2` to `7`, as in
/// `URI-JBSW-Y3DP-EHPK-3PXP-7K5A-7`. Despite the prefix it is not a URI, and the
/// specification calls it opaque. Only the shape is checked here: whether the
/// last character checks the others is not published.
///
/// A value of this type has that shape, so it is safe to put in a route such as
/// [`RECORD_PATH_TEMPLATE`](crate::RECORD_PATH_TEMPLATE).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct UniqueRegistrationIdentifier(String);

impl UniqueRegistrationIdentifier {
    /// Read `value` as a registration identifier.
    ///
    /// Nothing is trimmed and no case is changed: the value is taken as the
    /// registry wrote it.
    ///
    /// # Errors
    ///
    /// [`RegistryValidationError::InvalidRegistrationIdentifier`] where `value`
    /// does not have the published shape.
    pub fn parse(value: impl Into<String>) -> Result<Self, RegistryValidationError> {
        let value = value.into();
        if has_published_shape(&value) {
            Ok(Self(value))
        } else {
            Err(RegistryValidationError::InvalidRegistrationIdentifier { value })
        }
    }

    /// The identifier as the registry writes it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for UniqueRegistrationIdentifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for UniqueRegistrationIdentifier {
    type Error = RegistryValidationError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

impl From<UniqueRegistrationIdentifier> for String {
    fn from(identifier: UniqueRegistrationIdentifier) -> Self {
        identifier.0
    }
}

/// The published pattern,
/// `^URI-(?:[A-Z2-7]{4}-){4}[A-Z2-7]{4}-[A-Z2-7]$`.
fn has_published_shape(value: &str) -> bool {
    const GROUPS: [usize; 6] = [4, 4, 4, 4, 4, 1];

    let Some(rest) = value.strip_prefix("URI-") else {
        return false;
    };
    let mut groups = rest.split('-');
    GROUPS.iter().all(|&length| {
        groups.next().is_some_and(|group| {
            group.len() == length
                && group
                    .bytes()
                    .all(|b| matches!(b, b'A'..=b'Z' | b'2'..=b'7'))
        })
    }) && groups.next().is_none()
}
