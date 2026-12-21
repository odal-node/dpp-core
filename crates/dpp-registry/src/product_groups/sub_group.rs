//! [`ProductSubGroup`] — the registry's code for a product sub-group.

use serde::{Deserialize, Serialize};

use crate::error::RegistryValidationError;

/// The registry's code for a product sub-group, as `EVB` or `LMT` for batteries.
///
/// 📄 A free string in the published request. The valid codes are listed for
/// each group at [`PRODUCT_GROUPS_PATH`](crate::PRODUCT_GROUPS_PATH), and no
/// closed list is published, so none is invented here. A value is only ever not
/// blank.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ProductSubGroup(String);

impl ProductSubGroup {
    /// The sub-group under `code`.
    ///
    /// # Errors
    ///
    /// [`RegistryValidationError::MissingRequiredField`] where `code` is blank.
    pub fn new(code: impl Into<String>) -> Result<Self, RegistryValidationError> {
        let code = code.into();
        if code.trim().is_empty() {
            return Err(RegistryValidationError::MissingRequiredField(
                "productSubGroup".into(),
            ));
        }
        Ok(Self(code))
    }

    /// The code as the registry writes it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ProductSubGroup {
    type Error = RegistryValidationError;

    fn try_from(code: String) -> Result<Self, Self::Error> {
        Self::new(code)
    }
}

impl From<ProductSubGroup> for String {
    fn from(sub_group: ProductSubGroup) -> Self {
        sub_group.0
    }
}
