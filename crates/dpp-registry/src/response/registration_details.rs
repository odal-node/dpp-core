//! [`RegistrationDetails`] — one registration, as the registry's record routes answer it.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::RegistryStatusCode;
use crate::Granularity;

/// One version of one registration: the reply of
/// [`RECORD_PATH_TEMPLATE`](crate::RECORD_PATH_TEMPLATE), which gives the latest, and of
/// [`RECORD_VERSION_PATH_TEMPLATE`](crate::RECORD_VERSION_PATH_TEMPLATE).
///
/// 📄 **Published** as `DPPRegistrationDetails`, *DPP Registry Service API* 2.0.0. The
/// registry answers only the organisation that owns the registration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistrationDetails {
    /// The URL the passport is registered under.
    pub unique_product_identifier: String,
    /// The identifier the registry generated. Kept as sent: a reply is read even where it
    /// is not in the form [`UniqueRegistrationIdentifier`](crate::UniqueRegistrationIdentifier)
    /// checks.
    pub unique_registration_identifier: String,
    /// The product group's code, for example `BATTERIES`.
    pub product_group: String,
    /// The sub-group's code, for example `EVB`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_sub_group: Option<String>,
    /// The level the passport is registered at. A submission calls it `granularity`.
    pub granularity_level: Granularity,
    /// The model the passport is linked to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_identifier: Option<String>,
    /// The batch the passport is linked to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_identifier: Option<String>,
    /// When the passport was registered.
    pub registration_date: DateTime<Utc>,
    /// Where the registration stands. The published document types it as text and lists no
    /// values.
    pub status: RegistryStatusCode,
    /// The number of the latest version of this registration, from `1`.
    pub current_version: u32,
    /// The number of the version this reply describes, from `1`.
    pub registration_version: u32,
    /// When the registration last changed.
    pub last_updated: DateTime<Utc>,
    /// When the registration ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiration_date: Option<DateTime<Utc>>,
}
