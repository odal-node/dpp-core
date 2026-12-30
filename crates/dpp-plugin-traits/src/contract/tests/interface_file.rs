//! The constants say what the interface file says.

use super::super::*;

#[test]
fn the_name_and_version_are_the_ones_in_the_file() {
    let package = WIT
        .lines()
        .find_map(|line| line.strip_prefix("package "))
        .and_then(|line| line.strip_suffix(';'))
        .expect("the file declares a package");
    let (package, version) = package.split_once('@').expect("with a version");
    let (_, interface) = CONTRACT_INTERFACE.split_once('/').expect("an interface");

    assert_eq!(format!("{package}/{interface}"), CONTRACT_INTERFACE);
    assert!(WIT.contains(&format!("\ninterface {interface} {{")));
    assert!(WIT.contains(&format!("    export {interface};")));

    let version = semver::Version::parse(version).expect("a semantic version");
    assert_eq!(
        ContractVersion {
            major: version.major,
            minor: version.minor
        },
        ContractVersion::CURRENT
    );
}

/// A plugin that could ask for something is one a host has to grant something.
#[test]
fn the_contract_asks_the_host_for_nothing() {
    assert!(
        !WIT.lines().any(|line| line.trim().starts_with("import ")),
        "the interface file declares an import"
    );
}
