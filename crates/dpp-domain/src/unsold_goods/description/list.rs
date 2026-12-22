//! [`line_descriptions`] and [`line_description_list`] — the list, to the map and back.

use std::collections::BTreeSet;
use std::collections::btree_map::Entry;

use super::entry::LineDescription;
use super::error::LineDescriptionError;
use crate::identifier::CnCategory;
use crate::unsold_goods::LineDescriptions;

/// Read a list of descriptions into the map
/// [`aggregate`](crate::unsold_goods::aggregate) takes.
///
/// The categories of an entry are put in the order `aggregate` files a line under,
/// each once, so `["62", "61"]` describes the line of `["61", "62"]`.
///
/// # Errors
///
/// [`LineDescriptionError`] for an entry that names no category or one that is not a CN
/// chapter or heading, and for two entries that name the same categories. Each would
/// otherwise be ignored, and the line described by its categories instead.
pub fn line_descriptions(
    entries: impl IntoIterator<Item = LineDescription>,
) -> Result<LineDescriptions, LineDescriptionError> {
    let mut descriptions = LineDescriptions::new();
    for (index, entry) in entries.into_iter().enumerate() {
        let categories = entry
            .cn_categories
            .iter()
            .map(|category| CnCategory::parse(category.as_str()))
            .collect::<Result<BTreeSet<_>, _>>()
            .map_err(|reason| LineDescriptionError::Category { index, reason })?;
        if categories.is_empty() {
            return Err(LineDescriptionError::NoCategory { index });
        }
        match descriptions.entry(categories.into_iter().collect()) {
            Entry::Vacant(slot) => {
                slot.insert(entry.description);
            }
            Entry::Occupied(_) => return Err(LineDescriptionError::Duplicate { index }),
        }
    }
    Ok(descriptions)
}

/// Write the map as a list, in the order of its categories.
///
/// A blank wording counts as none and is left out, since the schema refuses one.
#[must_use]
pub fn line_description_list(descriptions: &LineDescriptions) -> Vec<LineDescription> {
    descriptions
        .iter()
        .filter(|(_, description)| !description.trim().is_empty())
        .map(|(cn_categories, description)| LineDescription {
            cn_categories: cn_categories.clone(),
            description: description.clone(),
        })
        .collect()
}
