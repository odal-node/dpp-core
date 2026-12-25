//! The life of a maker's identity, from the first passport to the end of the company.
//!
//! `cargo run -p dpp-vc --example did_webvh_history`

// An example prints: that is what it is for.
#![allow(clippy::print_stdout)]

use chrono::{DateTime, Utc};
use dpp_crypto::jws::signer::sign_typed_with;
use dpp_crypto::keystore::{KeyBackend, MemoryKeyStore};
use dpp_vc::{DidWebvhChangeKeys, DidWebvhHistory, DidWebvhLog};
use serde_json::json;

/// What a buyer sees who has the passport and the maker's log.
fn check(log: &DidWebvhLog, passport: &str, now: DateTime<Utc>) -> Result<(), anyhow::Error> {
    let history = DidWebvhHistory::read(log.did(), log.text(), now)?;
    let answer = match history.resolve_verification_key(passport) {
        Some(key) if dpp_crypto::jws::verify_jws(passport, &key).is_ok() => {
            "signed by a listed key"
        }
        _ => "NOT signed by a key the maker lists",
    };
    println!("   the first passport: {answer}");
    Ok(())
}

fn main() -> Result<(), anyhow::Error> {
    let at = |day: &str| format!("{day}T12:00:00Z").parse::<DateTime<Utc>>();
    let today = at("2027-01-10")?;

    // The keys on the maker's computer. They sign passports.
    let computer = MemoryKeyStore::new();
    computer.generate_key("maker")?;
    // The change keys, each somewhere safe. They sign changes of the identity, one each.
    let drawer = MemoryKeyStore::new();
    let start = drawer.generate_key("start")?;
    let in_drawer = drawer.generate_key("in the drawer")?;
    let at_the_bank = drawer.generate_key("at the bank")?;

    let keys = DidWebvhChangeKeys {
        signer: &start,
        next: &[in_drawer.public_key(), at_the_bank.public_key()],
    };
    let mut log = DidWebvhLog::start("acme.example", &computer, "maker", &keys, at("2024-03-01")?)?;
    println!("1. Acme starts: {}", log.did());

    let key = computer.load_key("maker")?;
    let kid = format!("{}#{}", log.did(), key.public_key().thumbprint_uri());
    let passport = json!({"serialNumber": "SN-4711", "remainingCapacity": "71 %"});
    let passport = sign_typed_with(&key, &passport, &kid, None, None)?;
    check(&log, &passport, today)?;

    // The computer breaks, and the key in the drawer is lost. A new computer and the key at
    // the bank are enough.
    let computer = MemoryKeyStore::new();
    computer.generate_key("maker")?;
    let new_in_drawer = drawer.generate_key("new, in the drawer")?;
    let keys = DidWebvhChangeKeys {
        signer: &at_the_bank,
        next: &[new_in_drawer.public_key()],
    };
    log.update_keys(&computer, "maker", &keys, at("2025-06-01")?)?;
    println!("2. The computer broke. A new one signs passports, and the old key stays listed");
    check(&log, &passport, today)?;

    let last = drawer.generate_key("last")?;
    let keys = DidWebvhChangeKeys {
        signer: &new_in_drawer,
        next: &[last.public_key()],
    };
    log.move_to(
        "volta.example",
        &computer,
        "maker",
        &keys,
        at("2026-05-01")?,
    )?;
    println!("3. Acme is called Volta now: {}", log.did());
    check(&log, &passport, today)?;

    log.finish(&computer, "maker", &last, at("2026-12-01")?)?;
    println!("4. The company closes. Nobody can change the identity any more");
    check(&log, &passport, today)?;
    Ok(())
}
