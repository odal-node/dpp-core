//! What a host is told about a plugin before it runs it.

use super::super::*;
use crate::error::PluginRefusal;

/// The name a plugin built for `version` exports.
fn export(version: &str) -> String {
    format!("{CONTRACT_INTERFACE}@{version}")
}

fn check(imports: &[&str], exports: &[&str]) -> Result<ContractVersion, PluginRefusal> {
    check_contract(imports.iter().copied(), exports.iter().copied())
}

#[test]
fn a_plugin_for_this_contract_that_asks_for_nothing_may_run() {
    let current = export("2.0.0");
    assert_eq!(check(&[], &[&current]), Ok(ContractVersion::CURRENT));
    // A patch corrects the text of the file and nothing it declares.
    assert_eq!(
        check(&[], &[&export("2.0.7")]),
        Ok(ContractVersion::CURRENT)
    );
    // A later contract may bring other interfaces beside this one.
    assert_eq!(
        check(&[], &["odal:plugin/later@2.1.0", &current]),
        Ok(ContractVersion::CURRENT)
    );
}

/// 🚨 The answer a newer plugin used to get was that it is compatible. It described
/// itself in terms an older host could not read, and a host took what it could not
/// read for a plugin that says nothing about itself.
#[test]
fn a_plugin_for_another_contract_is_refused_by_its_version() {
    for version in ["1.1.0", "2.1.0", "3.0.0", "2.0.0-rc.1"] {
        assert_eq!(
            check(&[], &[&export(version)]),
            Err(PluginRefusal::UnsupportedContract {
                plugin: version.to_owned(),
                host: ContractVersion::CURRENT,
            }),
            "{version}"
        );
    }
    assert_eq!(
        check(&[], &[&export("3.0.0")]).unwrap_err().to_string(),
        "the plugin was built for contract 3.0.0, and this host speaks 2.0"
    );
}

#[test]
fn one_supported_version_among_several_majors_is_enough() {
    let (next, current) = (export("3.0.0"), export("2.0.0"));
    assert_eq!(check(&[], &[&next, &current]), Ok(ContractVersion::CURRENT));
    assert_eq!(check(&[], &[&current, &next]), Ok(ContractVersion::CURRENT));
}

/// A runtime asked for `2.0.0` calls the newest export of major version 2 when the
/// exact one is missing. The one that was checked would not be the one that runs.
#[test]
fn two_versions_of_the_hosts_major_are_refused() {
    let supported = export("2.0.7");
    for other in ["2.1.0", "2.0.8", "2.0.0-rc.1"] {
        let other = export(other);
        for exports in [[&*supported, &*other], [&*other, &*supported]] {
            let refusal = check(&[], &exports).unwrap_err();
            let named = exports.map(str::to_owned).to_vec();
            assert_eq!(refusal, PluginRefusal::AmbiguousContract(named));
            assert_eq!(
                refusal.to_string(),
                format!(
                    "the component exports the contract more than once: {}",
                    exports.join(", ")
                )
            );
        }
    }
}

#[test]
fn a_plugin_that_asks_for_anything_is_refused() {
    let current = export("2.0.0");
    let refusal = check(&["wasi:cli/stderr@0.3.0", "odal:log/log"], &[&current]).unwrap_err();
    assert_eq!(
        refusal.to_string(),
        "the plugin imports wasi:cli/stderr@0.3.0, odal:log/log, and a plugin may import nothing"
    );
}

#[test]
fn a_component_that_is_not_a_plugin_is_told_apart_from_an_old_one() {
    for exports in [
        &[][..],
        &["wasi:http/handler@0.3.0"],
        // Names that only begin like the contract's.
        &["odal:plugin/product-groups@2.0.0"],
        &["odal:plugin/product-group-extra"],
    ] {
        assert_eq!(check(&[], exports), Err(PluginRefusal::NoContract));
    }
}

#[test]
fn a_version_that_cannot_be_read_is_a_refusal_of_its_own() {
    for name in [
        CONTRACT_INTERFACE.to_owned(),
        export(""),
        export("2"),
        export("two"),
        export("2.0.0@2.0.0"),
    ] {
        assert_eq!(
            check(&[], &[&name]),
            Err(PluginRefusal::UnreadableVersion(name.clone())),
            "{name}"
        );
    }
}

#[test]
fn a_minor_version_is_supported_up_to_the_hosts_own() {
    let ContractVersion { major, minor } = ContractVersion::CURRENT;
    let version = |major, minor| ContractVersion { major, minor };
    assert!(version(major, minor).is_supported());
    assert!((0..=minor).all(|older| version(major, older).is_supported()));
    assert!(!version(major, minor + 1).is_supported());
    assert!(!version(major + 1, 0).is_supported());
    assert!(!version(major - 1, minor).is_supported());
}
