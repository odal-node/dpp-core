//! This crate's copy of the interface file is the contract's own.

/// The bindings are generated from a file, and a published crate can only read its
/// own files, so there are two copies. Any program with a copy can hold it like
/// this.
#[test]
fn the_copy_is_the_contract() {
    assert_eq!(
        include_str!("../../../wit/plugin.wit"),
        dpp_plugin_traits::WIT
    );
}
