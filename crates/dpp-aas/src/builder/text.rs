//! What a text in an AAS document may hold: which characters, and how many.

use super::AasError;
use crate::model::{AasShell, AasSubmodel, AasSubmodelElement, MAX_VALUE_CHARS};

/// Whether the AAS metamodel takes `c` in a string: its constraint AASd-130, which is what
/// XML 1.0 can write.
const fn is_writable(c: char) -> bool {
    matches!(
        c,
        '\u{9}' | '\u{A}' | '\u{D}' | '\u{20}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}'
    )
}

/// Refuse a shell and submodels that hold a text no AAS document can.
///
/// A passport may hold such a character, since JSON writes every one, and it may hold a web
/// address or a serial longer than AAS takes. Dropping the one or cutting the other would
/// state a text the passport does not.
///
/// # Errors
/// [`AasError::UnwritableCharacter`] or [`AasError::ValueTooLong`] for the first one found.
pub(crate) fn refuse_unwritable(
    shell: &AasShell,
    submodels: &[AasSubmodel],
) -> Result<(), AasError> {
    let asset = &shell.asset_information;
    for id in &asset.specific_asset_ids {
        // The name too: a caller chooses the one of an asset that is not a product. Its
        // length is already refused with the identity, before anything is built.
        check_characters(&id.name, &id.name)?;
        check_value(&id.name, &id.value)?;
    }
    check_value("globalAssetId", &asset.global_asset_id)?;
    check_value(&shell.id_short, &shell.id)?;
    submodels.iter().try_for_each(|submodel| {
        // The shell refers to a submodel by its id, so this holds that key too.
        check_value(&submodel.id_short, &submodel.id)?;
        check_elements(&submodel.submodel_elements)
    })
}

fn check_elements(elements: &[AasSubmodelElement]) -> Result<(), AasError> {
    elements.iter().try_for_each(|element| match element {
        AasSubmodelElement::Property(p) => check_characters(&p.id_short, &p.value),
        AasSubmodelElement::MultiLanguageProperty(p) => p
            .value
            .iter()
            .try_for_each(|v| check_characters(&p.id_short, &v.text)),
        AasSubmodelElement::SubmodelElementCollection(c) => check_elements(&c.value),
        AasSubmodelElement::ReferenceElement(r) => r
            .value
            .keys
            .iter()
            .try_for_each(|key| check_value(&r.id_short, &key.value)),
    })
}

/// An identifier, a key or an asset id value, which AAS holds to a length as well.
fn check_value(id_short: &str, text: &str) -> Result<(), AasError> {
    check_characters(id_short, text)?;
    let length = text.chars().count();
    if length > MAX_VALUE_CHARS {
        return Err(AasError::ValueTooLong {
            id_short: id_short.to_owned(),
            length,
        });
    }
    Ok(())
}

fn check_characters(id_short: &str, text: &str) -> Result<(), AasError> {
    match text.chars().find(|c| !is_writable(*c)) {
        Some(character) => Err(AasError::UnwritableCharacter {
            id_short: id_short.to_owned(),
            character,
        }),
        None => Ok(()),
    }
}
