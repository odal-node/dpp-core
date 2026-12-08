#![no_main]
//! Fuzz reading a stored passport document — `Passport::from_stored` reads every
//! document a host holds, including ones written by older versions and ones
//! fetched from another operator, through the direct shape and the lens chain.
//! Property: it returns `Ok`/`Err` for any JSON document, never panics.

use std::sync::{LazyLock, OnceLock};

use dpp_domain::{Passport, ProductGroup};
use dpp_domain::catalog::ProductGroupCatalog;
use dpp_domain::schemas::LensRegistry;
use dpp_tests::fixtures::{passport_with, schema_compat_fixture};
use libfuzzer_sys::fuzz_target;

fn valid_passport() -> Vec<u8> {
    let data = schema_compat_fixture("textile", "1.4.0");
    let passport = passport_with(&ProductGroup::Textile, "1.4.0", data);
    serde_json::to_vec(&passport).expect("serialize the current textile fixture")
}

static VALID_PASSPORT: LazyLock<Vec<u8>> = LazyLock::new(valid_passport);

fn registries() -> &'static (LensRegistry, ProductGroupCatalog) {
    static REGISTRIES: OnceLock<(LensRegistry, ProductGroupCatalog)> = OnceLock::new();
    REGISTRIES.get_or_init(|| (LensRegistry::new(), ProductGroupCatalog::new()))
}

fuzz_target!(|data: &[u8]| {
    if let Ok(doc) = serde_json::from_slice::<serde_json::Value>(data) {
        let (lenses, catalog) = registries();
        let _ = Passport::from_stored(doc, lenses, catalog);
    }

    let Some((selector, edits)) = data.split_first() else {
        return;
    };
    let mut mutated = VALID_PASSPORT.clone();
    if *selector != 0 {
        for edit in edits.chunks(2) {
            let position = usize::from(edit[0]) % mutated.len();
            let mask = edit.get(1).copied().unwrap_or_default();
            mutated[position] ^= mask;
        }
    }
    if let Ok(doc) = serde_json::from_slice::<serde_json::Value>(&mutated) {
        let (lenses, catalog) = registries();
        let _ = Passport::from_stored(doc, lenses, catalog);
    }
});
