//! Schema compatibility follows inclusive semantic-version bounds only.

use dpp_plugin_traits::SchemaVersionRange;
use proptest::prelude::*;

fn version_text() -> impl Strategy<Value = String> {
    prop_oneof![
        (0u64..=4, 0u64..=20, 0u64..=20)
            .prop_map(|(major, minor, patch)| { format!("{major}.{minor}.{patch}") }),
        (0u64..=4, 0u64..=20, 0u64..=20, "[a-z]{1,6}", 0u64..=5).prop_map(
            |(major, minor, patch, label, revision)| {
                format!("{major}.{minor}.{patch}-{label}.{revision}")
            }
        ),
        "[a-zA-Z0-9.+_-]{0,20}",
    ]
}

fn range(min_version: String, max_version: String) -> SchemaVersionRange {
    SchemaVersionRange {
        min_version,
        max_version,
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn a_range_holds_inclusive_semver_bounds(
        min_version in version_text(),
        max_version in version_text(),
        requested in version_text(),
    ) {
        let expected = match (
            semver::Version::parse(&min_version),
            semver::Version::parse(&max_version),
            semver::Version::parse(&requested),
        ) {
            (Ok(minimum), Ok(maximum), Ok(requested)) => {
                minimum <= requested && requested <= maximum
            }
            _ => false,
        };
        prop_assert_eq!(range(min_version, max_version).contains(&requested), expected);
    }
}

#[test]
fn inverted_ranges_never_match() {
    for requested in ["1.0.0", "1.5.0", "2.0.0", "1.0.0-alpha.1"] {
        assert!(
            !range("2.0.0".to_owned(), "1.0.0".to_owned()).contains(requested),
            "{requested}"
        );
    }
}
