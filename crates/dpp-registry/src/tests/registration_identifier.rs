//! The registry's unique registration identifier.

use super::super::*;

/// The example the published registry document gives.
const PUBLISHED_EXAMPLE: &str = "URI-JBSW-Y3DP-EHPK-3PXP-7K5A-7";

#[test]
fn the_published_example_is_a_registration_identifier() {
    let identifier = UniqueRegistrationIdentifier::parse(PUBLISHED_EXAMPLE).unwrap();
    assert_eq!(identifier.as_str(), PUBLISHED_EXAMPLE);
    assert_eq!(identifier.to_string(), PUBLISHED_EXAMPLE);
    assert_eq!(PUBLISHED_EXAMPLE.len(), 30, "the published length");
    assert_eq!(
        serde_json::to_value(&identifier).unwrap(),
        PUBLISHED_EXAMPLE
    );
    let read: UniqueRegistrationIdentifier =
        serde_json::from_value(PUBLISHED_EXAMPLE.into()).unwrap();
    assert_eq!(read, identifier);
}

/// Each case breaks one part of the published pattern.
#[test]
fn a_value_outside_the_published_shape_is_refused() {
    for value in [
        "",
        "JBSW-Y3DP-EHPK-3PXP-7K5A-7",
        "uri-JBSW-Y3DP-EHPK-3PXP-7K5A-7",
        "URI-jbsw-Y3DP-EHPK-3PXP-7K5A-7",
        // 0, 1, 8 and 9 are outside the alphabet.
        "URI-JBS0-Y3DP-EHPK-3PXP-7K5A-7",
        "URI-JBSW-Y3DP-EHPK-3PXP-7K5A-8",
        // A group short, a group long, a missing and an extra group.
        "URI-JBS-Y3DP-EHPK-3PXP-7K5A-7",
        "URI-JBSWA-Y3DP-EHPK-3PXP-7K5A-7",
        "URI-JBSW-Y3DP-EHPK-3PXP-7",
        "URI-JBSW-Y3DP-EHPK-3PXP-7K5A-7-A",
        "URI-JBSW-Y3DP-EHPK-3PXP-7K5A-77",
        " URI-JBSW-Y3DP-EHPK-3PXP-7K5A-7",
        "URI-JBSW-Y3DP-EHPK-3PXP-7K5A-7/../x",
    ] {
        assert!(
            matches!(
                UniqueRegistrationIdentifier::parse(value),
                Err(RegistryValidationError::InvalidRegistrationIdentifier { .. })
            ),
            "{value:?} was accepted"
        );
        assert!(
            serde_json::from_value::<UniqueRegistrationIdentifier>(value.into()).is_err(),
            "{value:?} was read"
        );
    }
}
