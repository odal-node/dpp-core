//! The characters a text in an AAS document may hold.

use super::AasError;
use crate::model::{AasShell, AasSubmodel, AasSubmodelElement};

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
/// A passport may hold such a character: JSON writes every one. Dropping it would state a
/// text the passport does not.
///
/// # Errors
/// [`AasError::UnwritableCharacter`] for the first one found.
pub(crate) fn refuse_unwritable(
    shell: &AasShell,
    submodels: &[AasSubmodel],
) -> Result<(), AasError> {
    for id in &shell.asset_information.specific_asset_ids {
        // The name too: a caller chooses the one of an asset that is not a product.
        check(&id.name, &id.name)?;
        check(&id.name, &id.value)?;
    }
    submodels
        .iter()
        .try_for_each(|submodel| check_elements(&submodel.submodel_elements))
}

fn check_elements(elements: &[AasSubmodelElement]) -> Result<(), AasError> {
    elements.iter().try_for_each(|element| match element {
        AasSubmodelElement::Property(p) => check(&p.id_short, &p.value),
        AasSubmodelElement::MultiLanguageProperty(p) => {
            p.value.iter().try_for_each(|v| check(&p.id_short, &v.text))
        }
        AasSubmodelElement::SubmodelElementCollection(c) => check_elements(&c.value),
        AasSubmodelElement::ReferenceElement(r) => r
            .value
            .keys
            .iter()
            .try_for_each(|key| check(&r.id_short, &key.value)),
    })
}

fn check(id_short: &str, text: &str) -> Result<(), AasError> {
    match text.chars().find(|c| !is_writable(*c)) {
        Some(character) => Err(AasError::UnwritableCharacter {
            id_short: id_short.to_owned(),
            character,
        }),
        None => Ok(()),
    }
}
