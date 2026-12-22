//! The discloser's wording as a list: read into the map `aggregate` takes, and back.

use serde_json::json;

use crate::identifier::{CnCategoryError, DeclaredCommodityCode};
use crate::unsold_goods::{
    DiscardRecord, LineDescription, LineDescriptionError, LineDescriptions, aggregate,
    line_description_list, line_descriptions,
};

use super::common::*;

/// The list a request body holds.
fn received(body: serde_json::Value) -> Result<LineDescriptions, LineDescriptionError> {
    line_descriptions(serde_json::from_value::<Vec<LineDescription>>(body).expect("a list"))
}

#[test]
fn a_list_reads_into_the_map_and_back() {
    let body = json!([
        { "cnCategories": ["61", "62"], "description": "Gift sets" },
        { "cnCategories": ["8418"], "description": "Refrigerators" },
    ]);
    let descriptions = received(body.clone()).unwrap();
    assert_eq!(
        descriptions,
        LineDescriptions::from([
            (vec![category("61"), category("62")], "Gift sets".to_owned()),
            (vec![category("8418")], "Refrigerators".to_owned()),
        ])
    );
    assert_eq!(
        serde_json::to_value(line_description_list(&descriptions)).unwrap(),
        body
    );
}

/// `aggregate` files a line under its categories sorted and each once, so an entry in
/// another order, or that repeats one, would describe no line.
#[test]
fn an_entry_describes_its_line_in_whatever_order_it_names_the_categories() {
    let kit = DiscardRecord {
        cn_codes: vec![
            DeclaredCommodityCode::new("61091000"),
            DeclaredCommodityCode::new("62034231"),
        ],
        ..record()
    };
    for categories in [
        json!(["62", "61"]),
        json!(["62", "61", "62"]),
        json!([" 62", "61"]),
    ] {
        let descriptions =
            received(json!([{ "cnCategories": categories, "description": "Gift sets" }])).unwrap();
        let table = aggregate(std::slice::from_ref(&kit), &year(), &descriptions);
        assert_eq!(table.lines[0].description, "Gift sets", "{categories}");
    }
}

/// Two wordings for one line: neither is taken, and the later entry is named.
#[test]
fn two_entries_for_the_same_categories_are_refused() {
    let error = received(json!([
        { "cnCategories": ["61", "62"], "description": "Gift sets" },
        { "cnCategories": ["61"], "description": "Knitwear" },
        { "cnCategories": ["62", "61"], "description": "Clothing" },
    ]))
    .unwrap_err();
    assert_eq!(error, LineDescriptionError::Duplicate { index: 2 });
    assert!(error.to_string().contains("position 2"), "{error}");
}

/// Reading a category from JSON does not check it, so the conversion does: a mistyped
/// one would match no line, and the wording would be dropped with no error.
#[test]
fn an_entry_that_could_describe_no_line_is_refused() {
    assert_eq!(
        received(json!([{ "cnCategories": [], "description": "Nothing" }])),
        Err(LineDescriptionError::NoCategory { index: 0 })
    );
    assert_eq!(
        received(json!([
            { "cnCategories": ["62"], "description": "Clothing" },
            { "cnCategories": ["62034231"], "description": "Trousers" },
        ])),
        Err(LineDescriptionError::Category {
            index: 1,
            reason: CnCategoryError::InvalidFormat("62034231".to_owned()),
        })
    );
}

/// A blank wording counts as none, and the schema refuses one, so it is left out of the
/// list: written, it would have the whole list turned away.
#[test]
fn a_blank_wording_is_not_written() {
    let descriptions = LineDescriptions::from([
        (vec![category("61")], String::new()),
        (vec![category("62")], "Clothing".to_owned()),
        (vec![category("8418")], " ".to_owned()),
    ]);
    assert_eq!(
        serde_json::to_value(line_description_list(&descriptions)).unwrap(),
        json!([{ "cnCategories": ["62"], "description": "Clothing" }])
    );
}

#[test]
fn an_empty_list_describes_nothing() {
    assert!(received(json!([])).unwrap().is_empty());
    assert!(line_description_list(&LineDescriptions::new()).is_empty());
}
