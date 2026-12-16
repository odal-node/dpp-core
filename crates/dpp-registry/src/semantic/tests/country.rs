//! The alpha-3 table holds exactly the alpha-2 codes the workspace's own check accepts.

use dpp_rules::country_code_valid;

use crate::semantic::country::{alpha3, pairs};

#[test]
fn the_table_holds_exactly_the_assigned_alpha_2_codes() {
    for first in b'A'..=b'Z' {
        for second in b'A'..=b'Z' {
            let code = format!("{}{}", first as char, second as char);
            let in_table = pairs().iter().any(|(two, _)| *two == code);
            assert_eq!(in_table, country_code_valid(&code), "{code}");
        }
    }
}

#[test]
fn there_are_the_officially_assigned_countries() {
    assert_eq!(pairs().len(), 249);
}

#[test]
fn every_alpha_3_form_is_three_capitals_and_unique() {
    let mut seen: Vec<&str> = pairs().iter().map(|(_, three)| *three).collect();
    for three in &seen {
        assert_eq!(three.len(), 3, "{three}");
        assert!(three.bytes().all(|b| b.is_ascii_uppercase()), "{three}");
    }
    seen.sort_unstable();
    let before = seen.len();
    seen.dedup();
    assert_eq!(seen.len(), before, "two countries share an alpha-3 code");
}

#[test]
fn the_table_is_sorted_so_the_lookup_can_search_it() {
    assert!(pairs().windows(2).all(|pair| pair[0].0 < pair[1].0));
}

#[test]
fn known_countries_convert_to_their_alpha_3_codes() {
    let cases = [
        ("AT", "AUT"),
        ("DE", "DEU"),
        ("ES", "ESP"),
        ("FR", "FRA"),
        ("GB", "GBR"),
        ("IT", "ITA"),
        ("NL", "NLD"),
        ("PL", "POL"),
        ("SE", "SWE"),
        ("US", "USA"),
    ];
    for (two, three) in cases {
        assert_eq!(alpha3(two), Some(three), "{two}");
    }
}

#[test]
fn an_unassigned_code_has_no_alpha_3_form() {
    assert_eq!(alpha3("XX"), None);
    assert_eq!(alpha3("EU"), None, "a reserved code is not a country");
}
