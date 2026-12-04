//! The figure a delivery document states, and its schema.

use semver::Version;
use serde_json::{Value, json};

use crate::unsold_goods::{
    DELIVERY_FIGURE_SCHEMA_KEY, DeliveryFigure, RECORD_SCHEMA_KEY, document_schemas,
};

/// Whether `body` validates against the delivery-figure schema v1.0.0.
fn validates(body: &Value) -> bool {
    document_schemas()
        .validate(DELIVERY_FIGURE_SCHEMA_KEY, &"1.0.0".parse().unwrap(), body)
        .is_ok()
}

/// Units, a weight, or both, each optional: a document may state any of them.
#[test]
fn a_figure_may_state_units_a_weight_both_or_neither() {
    let read = |value: Value| serde_json::from_value::<DeliveryFigure>(value).unwrap();

    assert_eq!(
        read(json!({ "units": 5 })),
        DeliveryFigure {
            units: Some(5),
            grams: None
        }
    );
    assert_eq!(
        read(json!({ "grams": 1500 })),
        DeliveryFigure {
            units: None,
            grams: Some(1500)
        }
    );
    assert_eq!(
        read(json!({ "units": 5, "grams": 1500 })),
        DeliveryFigure {
            units: Some(5),
            grams: Some(1500)
        }
    );
    assert!(read(json!({})).states_nothing());
    assert!(DeliveryFigure::default().states_nothing());
}

/// A stated zero is a figure and an absent one is not, and the difference survives
/// the wire.
#[test]
fn a_figure_stating_zero_is_not_one_stating_nothing() {
    let zero = DeliveryFigure {
        units: Some(0),
        grams: None,
    };
    assert!(!zero.states_nothing());
    assert_eq!(serde_json::to_value(zero).unwrap(), json!({ "units": 0 }));
    assert_eq!(
        serde_json::to_value(DeliveryFigure::default()).unwrap(),
        json!({})
    );
}

/// A figure as the type writes it is a figure the schema admits, in each shape.
#[test]
fn a_figure_as_the_type_writes_it_validates() {
    for figure in [
        DeliveryFigure::default(),
        DeliveryFigure {
            units: Some(0),
            grams: None,
        },
        DeliveryFigure {
            units: None,
            grams: Some(12_500),
        },
        DeliveryFigure {
            units: Some(120),
            grams: Some(36_000),
        },
    ] {
        let value = serde_json::to_value(figure).unwrap();
        assert!(validates(&value), "{value}");
    }
}

/// What the schema turns away at the door, though the type's own reading is lenient.
#[test]
fn a_figure_offered_for_storage_is_held_to_its_shape() {
    let refused = [
        ("a negative number of units", json!({ "units": -1 })),
        ("a fractional number of units", json!({ "units": 1.5 })),
        ("a negative weight", json!({ "grams": -1 })),
        (
            "a weight in kilograms with decimals",
            json!({ "grams": 12.5 }),
        ),
        ("a number written as text", json!({ "units": "12" })),
        ("a misspelt property", json!({ "unit": 12 })),
        (
            "a document identifier inside the figure",
            json!({ "id": "a", "units": 1 }),
        ),
        ("something that is not an object", json!(12)),
    ];
    let accepted: Vec<String> = refused
        .iter()
        .filter(|(_, value)| validates(value))
        .map(|(why, value)| format!("{why}: {value}"))
        .collect();
    assert!(accepted.is_empty(), "accepted {accepted:#?}");
}

/// The figure sits beside the document: no discard record schema property carries it,
/// and the record schema is still the one version it was published as.
#[test]
fn the_discard_record_schema_is_unchanged() {
    let schemas = document_schemas();
    assert_eq!(
        schemas.versions_for(RECORD_SCHEMA_KEY),
        ["1.0.0".parse::<Version>().as_ref().unwrap()]
    );

    let raw = schemas
        .get(RECORD_SCHEMA_KEY, &"1.0.0".parse().unwrap())
        .expect("the record schema");
    let schema: Value = serde_json::from_str(raw).unwrap();
    let mut properties: Vec<&str> = schema["properties"]
        .as_object()
        .expect("properties")
        .keys()
        .map(String::as_str)
        .collect();
    properties.sort_unstable();
    assert_eq!(
        properties,
        [
            "cnCodes",
            "description",
            "discardedOn",
            "packagingIncluded",
            "reason",
            "reasonLabel",
            "receiver",
            "treatment",
            "units",
            "weight"
        ]
    );
}
