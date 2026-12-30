//! The rendered text of [`ProjectionError`], pinned.
//!
//! The projection's refusals are shown to people, so each variant's text is
//! written out here in full, and the error says it has no cause.

use std::error::Error;

use crate::semantic::ProjectionError;

#[test]
fn every_projection_error_renders_its_pinned_text() {
    let cases = [
        (
            ProjectionError::NotABattery,
            "the passport carries no battery product group data",
        ),
        (
            ProjectionError::NoSubgroup {
                category: "portable",
            },
            "a `portable` battery has no subgroup in the Commission battery model",
        ),
        (
            ProjectionError::UnmappedChemistry {
                code: "solid-state".to_owned(),
            },
            "chemistry `solid-state` has no concept in the Commission battery-chemistry code list",
        ),
        (
            ProjectionError::UnmappedCountry { code: "XX".into() },
            "`XX` is not a country with an ISO 3166-1 alpha-3 form",
        ),
        (
            ProjectionError::UnmappedMaterial {
                name: "unobtainium".into(),
            },
            "critical raw material `unobtainium` has no concept in the Commission code list",
        ),
        (
            ProjectionError::GranularityContradictsAct {
                stated: "batch",
                fixed: "item",
            },
            "the passport states `batch` granularity, but the act fixes `item` for batteries",
        ),
        (
            ProjectionError::UnmappedValue {
                element: "category",
            },
            "`category` holds a value this build does not map",
        ),
    ];
    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected, "{error:?}");
        assert!(error.source().is_none(), "{error:?}");
    }
}
