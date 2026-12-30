//! [`PassportHeader`] — the attributes EN 18223 Table 1 puts on a passport.

use chrono::{DateTime, Utc};
use serde::Serialize;

use super::carrier_link;
use super::error::{GranularityConflict, PassportHeaderError};
use super::status::DppStatus;
use crate::catalog::Granularity;
use crate::identifier::{ActorIdentifier, ActorIdentifierError, ProductIdentifier};
use crate::instrument::InstrumentCatalog;
use crate::passport::{CarrierLevel, Passport, passport_iri};

/// The header of a digital product passport: the attributes EN 18223:2026 clause
/// 4.1.2.1, Table 1, gives the `DigitalProductPassport` class.
///
/// One type, so that everything which states these attributes states the same
/// thing. Build it with [`from_passport`](Self::from_passport).
///
/// The member names, which members are mandatory and the values of `granularity`
/// (clause 4.1.2.2) are the standard's. Clause 5 and Annex A, which define its
/// JSON, have not been read here: how this type serialises is this crate's own
/// choice, and claims no conformance.
///
/// # Which passports it is for
///
/// Those of every product group, except the public document of an electric vehicle, light
/// means of transport or industrial battery. That one follows the European Commission's
/// battery model, whose shapes refuse, since release 2.0.0, a member they do not know. So
/// `dppSchemaVersion`, `economicOperatorId` and `facilityId` cannot stand in it, and its
/// `dppStatus` has two values of its own. It takes the passport id, the level and the content
/// specifications from here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PassportHeader {
    /// The passport id as `urn:uuid:` and the UUID. The standard asks for a
    /// globally unique id, preferably a URI.
    pub digital_product_passport_id: String,
    /// The product's identifier: for a GTIN, the GS1 Digital Link its data
    /// carrier holds (`qrCodeUrl`), which has to name that GTIN at the header's
    /// level; an identification link or a DID as it is.
    pub unique_product_identifier: String,
    /// The level of that identifier.
    pub granularity: Granularity,
    /// The reference standard the passport's schema refers to, as the caller
    /// states it. There is no default: naming a standard here says that the
    /// passport's JSON follows it.
    pub dpp_schema_version: String,
    /// The state of the passport, through [`DppStatus::of`].
    pub dpp_status: DppStatus,
    /// `updatedAt`, in UTC. A change of status moves it.
    pub last_updated: DateTime<Utc>,
    /// The responsible operator's EN 18219 clause 6 identifier, as
    /// [`ActorIdentifier::to_text`](crate::identifier::ActorIdentifier::to_text)
    /// writes it. A DID an operator names for itself is not one.
    pub economic_operator_id: String,
    /// The facility's, likewise. Absent when the passport records no facility,
    /// or one in a scheme no clause 6 route is known for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub facility_id: Option<String>,
    /// `contentSpecifications`, unchanged and in order. Absent when the passport
    /// records none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub content_specification_ids: Vec<String>,
}

impl PassportHeader {
    /// Every member's name, as it is serialised.
    pub const MEMBERS: &'static [&'static str] = &[
        "digitalProductPassportId",
        "uniqueProductIdentifier",
        "granularity",
        "dppSchemaVersion",
        "dppStatus",
        "lastUpdated",
        "economicOperatorId",
        "facilityId",
        "contentSpecificationIds",
    ];

    /// The header of `passport`, under the reference standard `dpp_schema_version`.
    ///
    /// # Errors
    ///
    /// [`PassportHeaderError::Draft`] for a draft. Otherwise an error names the
    /// first member that has no value or cannot be written: nothing is guessed.
    pub fn from_passport(
        passport: &Passport,
        dpp_schema_version: &str,
    ) -> Result<Self, PassportHeaderError> {
        let dpp_status = DppStatus::of(&passport.status).ok_or(PassportHeaderError::Draft)?;
        let unique_product_identifier = unique_product_identifier(passport)?;
        let granularity = Self::level(passport)?.ok_or_else(|| {
            missing(
                "granularity",
                "neither the passport nor an act states the level",
            )
        })?;
        check_carrier_link(passport, &unique_product_identifier, granularity)?;
        if dpp_schema_version.trim().is_empty() {
            return Err(missing(
                "dppSchemaVersion",
                "the caller named no reference standard",
            ));
        }
        Ok(Self {
            digital_product_passport_id: Self::passport_id(passport),
            unique_product_identifier,
            granularity,
            dpp_schema_version: dpp_schema_version.to_owned(),
            dpp_status,
            last_updated: passport.updated_at,
            economic_operator_id: economic_operator_id(passport)?,
            facility_id: facility_id(passport)?,
            content_specification_ids: Self::content_specification_ids(passport).to_vec(),
        })
    }

    /// The `digitalProductPassportId` of `passport`.
    #[must_use]
    pub fn passport_id(passport: &Passport) -> String {
        passport_iri(passport.id)
    }

    /// The level of `passport`'s identifier, held to the level an act fixes for
    /// its product group.
    ///
    /// For a GTIN it is what the data carrier prints after it
    /// ([`Passport::carrier_qualifier`]), and otherwise the level the passport
    /// states. Where an act fixes a level, that is the answer. `None` when
    /// neither names one: a level is never defaulted.
    ///
    /// # Errors
    ///
    /// [`GranularityConflict`] when the identifier is at one level and the act
    /// fixes another.
    pub fn level(passport: &Passport) -> Result<Option<Granularity>, GranularityConflict> {
        settle(
            identifier_level(passport),
            InstrumentCatalog::new().granularity_for(passport.product_group.catalog_key()),
        )
    }

    /// The `contentSpecificationIds` of `passport`, empty when it records none.
    #[must_use]
    pub fn content_specification_ids(passport: &Passport) -> &[String] {
        &passport.content_specifications
    }
}

/// The act's level wins; a level the passport states against it is refused.
pub(super) fn settle(
    stated: Option<Granularity>,
    fixed: Option<Granularity>,
) -> Result<Option<Granularity>, GranularityConflict> {
    match (stated, fixed) {
        (Some(stated), Some(fixed)) if stated != fixed => {
            Err(GranularityConflict { stated, fixed })
        }
        (stated, fixed) => Ok(fixed.or(stated)),
    }
}

fn missing(member: &'static str, reason: &'static str) -> PassportHeaderError {
    PassportHeaderError::Missing { member, reason }
}

fn product_identifier(passport: &Passport) -> Option<&ProductIdentifier> {
    passport.product_group_data.as_ref()?.product_identifier()
}

fn unique_product_identifier(passport: &Passport) -> Result<String, PassportHeaderError> {
    const MEMBER: &str = "uniqueProductIdentifier";
    match product_identifier(passport) {
        Some(ProductIdentifier::Gs1 { .. }) => passport
            .qr_code_url
            .as_deref()
            .filter(|link| !link.trim().is_empty())
            .map(str::to_owned)
            .ok_or_else(|| {
                missing(
                    MEMBER,
                    "a GTIN is written as its data carrier link, and `qrCodeUrl` holds none",
                )
            }),
        Some(ProductIdentifier::IdentificationLink { url }) => Ok(url.clone()),
        Some(ProductIdentifier::Did { did }) => Ok(did.clone()),
        None => Err(missing(
            MEMBER,
            "the product group data carries no product identifier",
        )),
    }
}

/// Refuse a data carrier link that names another product than the passport's GTIN, or that
/// GTIN at another level than the header states.
fn check_carrier_link(
    passport: &Passport,
    link: &str,
    level: Granularity,
) -> Result<(), PassportHeaderError> {
    match product_identifier(passport) {
        Some(ProductIdentifier::Gs1 { gtin })
            if carrier_link::level_of(link, gtin.as_str()) != Some(level) =>
        {
            Err(PassportHeaderError::Contradiction {
                member: "uniqueProductIdentifier",
                reason: "`qrCodeUrl` is no web address that names the passport's GTIN at the level of the header",
            })
        }
        _ => Ok(()),
    }
}

/// The level of the product identifier, before any act is consulted.
fn identifier_level(passport: &Passport) -> Option<Granularity> {
    if !matches!(
        product_identifier(passport),
        Some(ProductIdentifier::Gs1 { .. })
    ) {
        return passport.granularity;
    }
    passport
        .carrier_qualifier()
        .map(|qualifier| match qualifier.level() {
            CarrierLevel::Model => Granularity::Model,
            CarrierLevel::Batch => Granularity::Batch,
            CarrierLevel::Serial => Granularity::Item,
        })
        // A batch-level passport with no batch id has no carrier to print.
        .or(passport.granularity)
}

fn economic_operator_id(passport: &Passport) -> Result<String, PassportHeaderError> {
    const MEMBER: &str = "economicOperatorId";
    let none = || {
        missing(
            MEMBER,
            "no identifier of the responsible operator is recorded",
        )
    };
    let identifier = passport
        .responsible_operator
        .as_ref()
        .and_then(|snapshot| snapshot.operator.actor_identifier())
        .ok_or_else(none)?
        .map_err(|source| PassportHeaderError::Identifier {
            member: MEMBER,
            source,
        })?;
    written(MEMBER, &identifier)?.ok_or_else(none)
}

fn facility_id(passport: &Passport) -> Result<Option<String>, PassportHeaderError> {
    const MEMBER: &str = "facilityId";
    let Some(facility) = &passport.facility else {
        return Ok(None);
    };
    match facility.actor_identifier() {
        // No clause 6 scheme is known for this one, so there is no text to write.
        Err(ActorIdentifierError::Unmapped { .. }) => Ok(None),
        Err(source) => Err(PassportHeaderError::Identifier {
            member: MEMBER,
            source,
        }),
        Ok(identifier) => written(MEMBER, &identifier),
    }
}

/// `identifier` as text, checked first: nothing that fails its scheme is written.
fn written(
    member: &'static str,
    identifier: &ActorIdentifier,
) -> Result<Option<String>, PassportHeaderError> {
    identifier
        .validate()
        .map_err(|source| PassportHeaderError::Identifier { member, source })?;
    Ok(identifier.to_text())
}
