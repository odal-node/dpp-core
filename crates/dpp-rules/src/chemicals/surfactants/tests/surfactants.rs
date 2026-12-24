//! Tests of the `surfactants` module.

use super::super::*;

fn surf<'a>(name: &'a str, band: &'a str) -> SurfactantInput<'a> {
    SurfactantInput {
        name,
        concentration_band: band,
        cas_number: None,
    }
}

#[test]
fn surfactant_bands_and_validation() {
    assert!(surfactant_band_valid("5-15%"));
    assert!(!surfactant_band_valid("lots"));

    assert!(validate_surfactants(&[surf("LAS", "5-15%")]).is_ok());
    assert!(validate_surfactants(&[]).is_err());
    assert!(validate_surfactants(&[surf("LAS", "lots")]).is_err());
}

#[test]
fn every_entry_is_checked_and_the_one_at_fault_is_named() {
    let ok = surf("LAS", "5-15%");
    for bad in [surf("APEO", "lots"), surf("", "<5%")] {
        let err = validate_surfactants(&[ok, bad]).unwrap_err();
        assert!(err.contains("surfactants[1]"), "unexpected: {err}");
    }
}

#[test]
fn cas_number_threaded_through() {
    let s = SurfactantInput {
        name: "LAS",
        concentration_band: "5-15%",
        cas_number: Some("25155-30-0"),
    };
    assert!(validate_surfactants(&[s]).is_ok());
}
