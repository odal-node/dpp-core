use chrono::{DateTime, Utc};
use dpp_domain::{PassportId, passport_iri};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// Re-export the canonical access vocabulary from dpp-domain.
pub use dpp_domain::{Audience, CredentialRole};

// ─── Credential subject ─────────────────────────────────────────────────────

/// The claims inside a DPP access credential.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DppCredentialSubject {
    /// DID of the credential holder (the entity being granted access).
    pub id: String,
    /// Legal name of the credential holder.
    pub name: String,
    /// What the holder is attested to be.
    pub role: CredentialRole,
    /// ISO 3166-1 alpha-2 country code of the holder's registration.
    pub country: String,
    /// ProductGroup(s) this credential applies to (e.g., `["textile"]`).
    /// Empty means all product groups.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub product_groups: Vec<String>,
    /// Specific product categories this credential covers.
    /// Empty means all categories within the product groups.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub product_categories: Vec<String>,
    /// The passports this credential is for, each written as its
    /// [`passport_iri`] and read in no other form.
    ///
    /// A credential that names some is good for those and for the passports that replace them,
    /// and for no other. One that names none covers
    /// every passport the groups and categories do, unless its role is
    /// [for named passports](CredentialRole::is_for_named_passports): the credential of a
    /// purchaser that names none is good for no passport at all.
    #[serde(
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "as_iris",
        deserialize_with = "from_iris",
        default
    )]
    pub passports: Vec<PassportId>,
}

/// The passports as IRIs. A reader of linked data takes a bare UUID for a relative address.
fn as_iris<S: Serializer>(passports: &[PassportId], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(passports.iter().copied().map(passport_iri))
}

/// Only what [`as_iris`] writes. To a reader of linked data any other text names something else
/// than the passport, and two readers of one credential must not disagree about that.
fn from_iris<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<PassportId>, D::Error> {
    Vec::<String>::deserialize(deserializer)?
        .into_iter()
        .map(|iri| {
            iri.parse()
                .ok()
                .map(PassportId)
                .filter(|passport| passport_iri(*passport) == iri)
                .ok_or_else(|| D::Error::custom(format!("`{iri}` is not the IRI of a passport")))
        })
        .collect()
}

// ─── Verifiable Credential envelope ─────────────────────────────────────────

/// A W3C Verifiable Credential for DPP access.
///
/// Follows the VC Data Model v2.0 structure with DPP-specific extensions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DppAccessCredential {
    /// JSON-LD context (always includes the VC context).
    #[serde(rename = "@context")]
    pub context: Vec<Value>,
    /// Credential type (always includes "VerifiableCredential").
    #[serde(rename = "type")]
    pub credential_type: Vec<String>,
    /// Unique credential ID (UUID-based URI).
    pub id: String,
    /// DID of the issuer (the authority granting access).
    pub issuer: String,
    /// When the credential was issued.
    pub valid_from: DateTime<Utc>,
    /// When the credential expires (mandatory for DPP credentials).
    pub valid_until: DateTime<Utc>,
    /// The access claims.
    pub credential_subject: DppCredentialSubject,
    /// Credential status for revocation checking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credential_status: Option<CredentialStatus>,
}

/// Credential status descriptor for revocation checking.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CredentialStatus {
    /// URL to check revocation status.
    pub id: String,
    /// Status method type. Per W3C Bitstring Status List v1.0 this is
    /// `"BitstringStatusListEntry"` (the older `"StatusList2021Entry"` is dated).
    #[serde(rename = "type")]
    pub status_type: String,
    /// What the list this entry points into records: `revocation`,
    /// `suspension`, or another purpose. Bitstring Status List v1.0 requires it
    /// as a string, and so does its test suite, so an entry without one does not
    /// deserialise. A revocation check answers only for `revocation`.
    pub status_purpose: String,
    /// Index in the status list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_list_index: Option<String>,
    /// URL of the status list credential.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_list_credential: Option<String>,
}
