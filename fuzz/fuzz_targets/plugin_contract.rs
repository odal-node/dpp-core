#![no_main]
//! Fuzz what a host asks of a plugin before it runs it: the names a component file
//! states, and the schema versions its descriptor states. Whoever wrote the plugin
//! chose both (see `docs/architecture/PLUGIN-HOST.md`).
//!
//! The input is lines: names of imports, a line holding only `-`, then names of
//! exports. Properties: neither check panics, a component that is accepted imports
//! nothing and exports the contract by name, once in its major version, and the
//! version that is reported is one this crate supports.

use dpp_plugin_traits::{CONTRACT_INTERFACE, SchemaVersionRange, check_contract};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let (imports, exports) = text.split_once("\n-\n").unwrap_or(("", text));
    let imports: Vec<&str> = imports.lines().collect();
    let exports: Vec<&str> = exports.lines().collect();
    if let Ok(version) = check_contract(imports.iter().copied(), exports.iter().copied()) {
        assert!(
            imports.is_empty(),
            "accepted a plugin that imports {imports:?}"
        );
        assert!(version.is_supported());
        let mut fit = exports
            .iter()
            .filter(|name| check_contract([], [**name]).is_ok());
        let named = format!("{CONTRACT_INTERFACE}@{}.", version.major);
        assert!(fit.next().is_some_and(|name| name.starts_with(&named)));
        assert!(fit.next().is_none(), "accepted one of several");
    }

    if let [min, max, asked, ..] = exports.as_slice() {
        let range = SchemaVersionRange {
            min_version: (*min).to_owned(),
            max_version: (*max).to_owned(),
        };
        let _ = range.contains(asked);
    }
});
