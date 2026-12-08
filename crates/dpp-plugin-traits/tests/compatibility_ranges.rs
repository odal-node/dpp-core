//! Schema compatibility follows inclusive semantic-version bounds only.

use dpp_plugin_traits::{
    AbiVersion, CompatibilityStatus, PluginCapabilities, SchemaVersionRange, check_compatibility,
};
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

fn capabilities(min_version: String, max_version: String) -> PluginCapabilities {
    PluginCapabilities {
        abi_version: AbiVersion::current(),
        supported_schemas: vec![SchemaVersionRange {
            min_version,
            max_version,
        }],
        capabilities: Vec::new(),
        min_host_version: None,
        max_fuel: None,
        max_memory_bytes: None,
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn compatibility_matches_inclusive_semver_bounds(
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
        let actual = check_compatibility(
            &capabilities(min_version, max_version),
            Some(&requested),
            &[],
        );
        prop_assert_eq!(
            matches!(actual, CompatibilityStatus::Compatible),
            expected,
        );
    }
}

#[test]
fn inverted_ranges_never_match() {
    for requested in ["1.0.0", "1.5.0", "2.0.0", "1.0.0-alpha.1"] {
        let result = check_compatibility(
            &capabilities("2.0.0".to_owned(), "1.0.0".to_owned()),
            Some(requested),
            &[],
        );
        assert_ne!(result, CompatibilityStatus::Compatible, "{requested}");
    }
}
