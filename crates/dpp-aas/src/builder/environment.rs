//! Builds an AAS environment from a passport, and the error it can fail with.

use dpp_domain::access::redact_passport;
use dpp_domain::catalog::Granularity;
use dpp_domain::{Audience, Passport};

use super::refuse_unwritable;
use crate::identity::AssetIdentity;
use crate::model::{
    AasEnvironment, AasSemId, AasShell, AasSubmodel, AasSubmodelElement, AssetInformation,
    SpecificAssetId,
};
use crate::product_groups;

/// Why an AAS projection could not be built.
#[derive(Debug)]
#[non_exhaustive]
pub enum AasError {
    /// The passport did not survive a masking round-trip. Structural, not a
    /// permissions failure: the disclosure policy removed a field the passport
    /// requires to exist, so no honest projection can be produced for that
    /// audience. Fails closed rather than emitting a partial shell.
    Masking(String),
    /// A caller-chosen asset identity claimed a `specificAssetId` name that a
    /// clause 5 scheme derives, which would let the escape hatch file one kind
    /// of value under another kind's label — the defect `AssetIdentity` exists
    /// to remove. See `RESERVED_ASSET_ID_NAMES`.
    ReservedAssetIdName(String),
    /// A caller-chosen asset identity carries a value that cannot appear in a
    /// URI, so no honest `globalAssetId` can be built from it.
    ///
    /// Checked here because nothing downstream does: the AAS reference
    /// implementation verifies `globalAssetId`'s length and not its syntax.
    UnusableAssetIdentity(String),
    /// A text stated in one language is longer than an AAS language string can hold.
    ///
    /// IDTA AAS Part 1 caps the `text` of a `LangStringTextType` at
    /// [`MAX_LANG_STRING_TEXT_CHARS`](crate::property::MAX_LANG_STRING_TEXT_CHARS) characters.
    /// The text is not cut to fit: a shortened text would state less than the passport does,
    /// under the passport's name.
    ///
    /// **The whole export is refused, not the one element.** The domain accepts a text of any
    /// length, and publishing does not build an AAS, so a passport can be signed and stored
    /// with a translation that no AAS can carry, and the refusal then comes when a consumer
    /// asks for the export. An integration that needs the AAS builds it before it publishes,
    /// and treats this error as a reason to correct the text in a new revision. The signed
    /// record is never rewritten to make an export fit.
    LanguageTextTooLong {
        /// The `idShort` of the element the text belongs to.
        id_short: String,
        /// The language tag of the text.
        language: String,
        /// The text's length, in characters.
        length: usize,
    },
    /// A text holds a character that no AAS document can.
    ///
    /// The AAS metamodel (constraint AASd-130) takes the characters XML 1.0 can write: no
    /// control character other than tab, line feed and carriage return, and neither U+FFFE
    /// nor U+FFFF. A passport can hold one, since JSON writes every character. The whole export
    /// is refused, as for [`LanguageTextTooLong`](Self::LanguageTextTooLong), and the character
    /// is not dropped.
    UnwritableCharacter {
        /// The `idShort` of the element the text belongs to, or the name of the asset
        /// identifier.
        id_short: String,
        /// The first such character.
        character: char,
    },
    /// A value is longer than an AAS document can hold.
    ///
    /// The AAS metamodel holds an identifier, the key of a reference and the value of an asset
    /// identifier to 2000 characters in revision 3.0, the shortest limit of the published ones.
    /// A passport can hold a longer web address, link, DID, serial or batch. The whole export
    /// is refused, as for [`LanguageTextTooLong`](Self::LanguageTextTooLong), and the value is
    /// not cut.
    ValueTooLong {
        /// The `idShort` of the element the value belongs to, the name of the asset
        /// identifier, or `globalAssetId`. For the `id` of the shell or of a submodel, the
        /// `idShort` of that shell or submodel.
        id_short: String,
        /// The value's length, in characters.
        length: usize,
    },
}

impl std::fmt::Display for AasError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Masking(m) => write!(f, "passport did not survive masking: {m}"),
            Self::ReservedAssetIdName(n) => write!(
                f,
                "asset id name '{n}' is reserved for an identifier scheme and may \
                 not be chosen by a caller"
            ),
            Self::UnusableAssetIdentity(m) => {
                write!(f, "asset identity cannot form an identifier: {m}")
            }
            Self::LanguageTextTooLong {
                id_short,
                language,
                length,
            } => write!(
                f,
                "the {language} text of '{id_short}' is {length} characters, and an AAS \
                 language string holds at most {}",
                crate::property::MAX_LANG_STRING_TEXT_CHARS
            ),
            Self::UnwritableCharacter {
                id_short,
                character,
            } => write!(
                f,
                "the text of '{id_short}' holds U+{:04X}, which no AAS document can hold",
                u32::from(*character)
            ),
            Self::ValueTooLong { id_short, length } => write!(
                f,
                "'{id_short}' holds a value of {length} characters, and AAS takes at most {} \
                 there",
                crate::model::MAX_VALUE_CHARS
            ),
        }
    }
}

impl std::error::Error for AasError {}

/// Map a [`Passport`] and a caller-chosen asset identity into a complete AAS
/// shell + submodels, carrying only what `audience` may see.
///
/// Returns `(AasShell, Vec<AasSubmodel>)`. The shell's `submodels` list
/// contains only ID references; the payloads are in the `Vec`.
///
/// `identity` becomes the `globalAssetId` and the first `specificAssetId`, whose name
/// follows from its scheme. It is a parameter, and not read off the passport, so that the
/// asset identity stays the caller's to decide — a file export, or an asset the
/// passport's identifier does not name, needs one the passport does not carry.
/// [`AssetIdentity::from_passport`] is the usual one. The `ProductIdentification`
/// submodel states the passport's own identifier as `productIdentifier` either way.
///
/// # Masking
///
/// The passport is filtered **before** any mapper sees it, through the same
/// [`redact_passport`] seam the public view uses — not filtered afterwards,
/// and never by the mappers themselves. This is the whole contract: a mapper
/// that assembled its own field list would eventually disagree with the
/// canonical one, and the direction it disagrees in is the direction that
/// leaks. There is deliberately no unmasked entry point.
///
/// The round-trip works because every non-public field in the catalog is
/// optional on its typed struct, so a redacted document still deserialises with
/// those fields absent and the mappers simply do not emit them.
///
/// A web address that is blank is no reference: a `didWebUrl`, a repair, due diligence or
/// disassembly address that says nothing has no element.
///
/// A product group the catalog does not describe has **no** field classified, so the
/// filter alone would pass its whole payload through. Such a product group is reduced
/// to its `product_group` discriminant instead, before any mapper runs, for **every**
/// audience — an unmodelled product group has no field policy for any of them, so a
/// credentialed reader must not receive more of it than an anonymous one. The
/// product group stays identified: `ProductIdentification` carries the tag.
///
/// That is a property of this function, not of any particular caller: handing it
/// a complete, unredacted passport is safe.
///
/// # Errors
///
/// [`AasError::Masking`] if the filtered document no longer deserialises into a
/// `Passport` — a required field was classified non-public, which is a policy
/// defect rather than a caller error.
///
/// [`AasError::LanguageTextTooLong`] if a text the battery states by language, in
/// `extinguishingAgent`, `cycleLifeReferenceTest` or `notInUseTemperatureRangeTest`, has an
/// entry longer than an AAS language string holds. It refuses the whole result: the shell and
/// every submodel, not that element alone, and no part of it falls back to the plain string
/// a battery may also state. A text is never cut to fit. The passport is valid and stays so;
/// only its AAS export is refused, and a caller that needs one checks by building it before
/// it publishes, since publishing does not.
///
/// [`AasError::UnwritableCharacter`] if a text that would be exported holds a character no AAS
/// document can, such as a control character. It refuses the whole result in the same way.
///
/// [`AasError::ValueTooLong`] if a web address, a serial, a batch or an asset identifier that
/// would be exported is longer than AAS takes there. It refuses the whole result too.
pub fn build_aas_from_passport(
    passport: &Passport,
    identity: AssetIdentity<'_>,
    audience: Audience,
) -> Result<(AasShell, Vec<AasSubmodel>), AasError> {
    // Before anything is built from it: a name no scheme derives, and a value
    // that can appear in a URI. Fails closed rather than emitting a shell whose
    // asset identifier is not one.
    identity.validate()?;

    let passport = &mask(passport, audience)?;
    let passport_id = passport.id.to_string();

    let mut specific_asset_ids = vec![
        SpecificAssetId {
            name: identity.asset_id_name()?.to_owned(),
            value: identity.value().to_owned(),
        },
        // 🚨 Named for what it is. This slot used to be `serialId` and carried
        // `passport.id` — an internal UUID, documented elsewhere as an opaque
        // link and explicitly *not* a legal identifier, published in a document
        // an integrator reads as the unit's serial number. `serial_number` is a
        // real field on the envelope and was never read here at all.
        SpecificAssetId {
            name: "passportId".into(),
            value: passport_id.clone(),
        },
    ];
    // A blank one names nothing, and the metamodel wants at least one character.
    if let Some(serial) = passport.serial_number.as_ref().filter(|s| stated(s)) {
        specific_asset_ids.push(SpecificAssetId {
            name: "serialId".into(),
            value: serial.clone(),
        });
    }
    if let Some(batch) = passport.batch_id.as_ref().filter(|s| stated(s)) {
        specific_asset_ids.push(SpecificAssetId {
            name: "batchId".into(),
            value: batch.clone(),
        });
    }

    let mut submodels = vec![
        product_groups::build_product_identification_submodel(passport),
        product_groups::build_manufacturer_submodel(passport),
        product_groups::build_environmental_impact_submodel(passport),
        product_groups::build_material_composition_submodel(passport),
        product_groups::build_repairability_submodel(passport),
    ];
    if let Some(sd) = &passport.product_group_data {
        submodels.push(product_groups::build_product_group_submodel(
            sd,
            &passport_id,
        )?);
    }
    // Once every mapper has run: one that writes the members it has no element for would
    // otherwise write a left-out address again, as a text.
    for submodel in &mut submodels {
        drop_blank_references(&mut submodel.submodel_elements);
    }

    let shell = AasShell {
        id: format!("urn:odal-node:aas:{passport_id}"),
        id_short: "DigitalProductPassport".into(),
        model_type: "AssetAdministrationShell".into(),
        asset_information: AssetInformation {
            asset_kind: asset_kind_for(passport.granularity).into(),
            global_asset_id: identity.global_asset_id(),
            specific_asset_ids,
        },
        submodels: submodels
            .iter()
            .map(|s| AasSemId::submodel(&s.id))
            .collect(),
    };

    refuse_unwritable(&shell, &submodels)?;
    Ok((shell, submodels))
}

/// Apply the one audience redaction to the whole passport document, before any
/// mapper sees it.
fn mask(passport: &Passport, audience: Audience) -> Result<Passport, AasError> {
    // One redaction, shared with every other surface that serves a passport.
    //
    // This used to resolve the policy and apply its own backstops here. That was
    // not wrong — it was version-pinned, it fail-closed on an unknown product
    // group, and it carried an *extra* guard the other surfaces did not. That
    // asymmetry was the problem: the strictest reading of "who sees what" lived
    // on whichever surface someone had most recently thought about, and a rule
    // held in three places had already drifted into three answers.
    //
    // `redact_passport` now owns policy resolution, the filter, both backstops
    // and the proof strip. Everything downstream of this line is projection.
    let unread = match passport.product_group_data.as_ref() {
        Some(dpp_domain::ProductGroupData::Unread {
            product_group,
            reason,
            ..
        }) => Some((product_group.clone(), reason.clone())),
        _ => None,
    };
    let view = redact_passport(passport, audience).into_value();

    if let Some((product_group, reason)) = unread {
        // The redacted view is intentionally allowed to omit schema-required
        // fields. Preserve exactly the audience-filtered payload without
        // attempting to turn it back into typed product-group data.
        let mut envelope = view.clone();
        let payload = envelope
            .as_object_mut()
            .and_then(|object| object.remove("productGroupData"));
        let mut masked: Passport = serde_json::from_value(envelope)
            .map_err(|error| AasError::Masking(format!("redacted envelope is invalid: {error}")))?;
        if let Some(payload) = payload.filter(|payload| !payload.is_null()) {
            masked.product_group_data = Some(dpp_domain::ProductGroupData::Unread {
                product_group,
                payload,
                reason,
            });
        }
        return Ok(masked);
    }

    serde_json::from_value(view)
        .map_err(|error| AasError::Masking(format!("redacted document no longer valid: {error}")))
}

/// Build a complete [`AasEnvironment`] — the self-contained document form,
/// shells and submodels in one payload.
///
/// Delegates to [`build_aas_from_passport`], so the passport is masked for
/// `audience` before any mapper sees it and there is no envelope-shaped route
/// around the disclosure seam. Every consumer that needs a whole-document AAS —
/// an HTTP door serving `application/aas+json`, an AASX package, a conformance
/// check — builds it here, so the encodings cannot disagree about content.
///
/// # Errors
///
/// Those of [`build_aas_from_passport`], unchanged.
pub fn build_aas_environment(
    passport: &Passport,
    identity: AssetIdentity<'_>,
    audience: Audience,
) -> Result<AasEnvironment, AasError> {
    let (shell, submodels) = build_aas_from_passport(passport, identity, audience)?;
    Ok(AasEnvironment {
        asset_administration_shells: vec![shell],
        submodels,
        concept_descriptions: Vec::new(),
    })
}

/// Whether a text says anything.
pub(crate) fn stated(text: &str) -> bool {
    !text.trim().is_empty()
}

/// Leave out each reference to a blank address: it points nowhere, and the key of a reference
/// holds at least one character. A blank serial or batch is no element either.
fn drop_blank_references(elements: &mut Vec<AasSubmodelElement>) {
    elements.retain_mut(|element| match element {
        AasSubmodelElement::ReferenceElement(r) => r.value.keys.iter().all(|k| stated(&k.value)),
        AasSubmodelElement::SubmodelElementCollection(c) => {
            drop_blank_references(&mut c.value);
            true
        }
        _ => true,
    });
}

/// The AAS `assetKind` a passport's registration level implies.
///
/// 🚨 `"Instance"` was hardcoded, under a doc comment asserting a passport
/// "describes one manufactured item or batch, never a product type
/// definition". [`Granularity::Model`] is exactly a product type definition —
/// *one passport covering every unit sharing a model's specifications* — so
/// the claim was false for one of the three levels the model admits.
///
/// `Batch` and `Item` both describe manufactured things and stay `"Instance"`.
/// `None` also stays `"Instance"`: granularity is `Option` because the envelope
/// is additive-only and an act may leave the level unfixed, so absence means
/// "not stated" and the prior behaviour is the honest default for it.
const fn asset_kind_for(granularity: Option<Granularity>) -> &'static str {
    match granularity {
        Some(g) if g.describes_a_type() => "Type",
        _ => "Instance",
    }
}
