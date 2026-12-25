//! Tests for the Art. 3 category a CN code is disclosed under.

use super::super::disclosure::{
    annex_ii_headings_in_chapter, category_of_cn_code, total_destruction_pct,
};

/// Heading 8516 is listed in Annex II, so Art. 3 requires four digits.
#[test]
fn an_annex_ii_heading_is_filed_at_four_digits() {
    assert_eq!(category_of_cn_code("85161000"), Some("8516"));
    assert_eq!(category_of_cn_code("420321"), Some("4203"));
    assert_eq!(category_of_cn_code("9503000000"), Some("9503"));
}

/// Heading 6203 is not listed in Annex II, so the chapter is the category.
#[test]
fn a_code_outside_annex_ii_is_filed_at_its_chapter() {
    assert_eq!(category_of_cn_code("62034200"), Some("62"));
    assert_eq!(category_of_cn_code("640399"), Some("64"));
}

/// A chapter holding an Annex II heading still files its other headings at two
/// digits: 8517 is listed, 8514 is not.
#[test]
fn a_heading_beside_an_annex_ii_heading_is_still_filed_at_its_chapter() {
    assert_eq!(category_of_cn_code("85141000"), Some("85"));
}

/// A code that is not six, eight or ten digits has no category.
#[test]
fn a_code_that_is_not_six_eight_or_ten_digits_has_no_category() {
    for unreadable in [
        "",
        "62",
        "6203",
        "62034",
        "620342000",
        "6203420x",
        "abcdefgh",
    ] {
        assert_eq!(category_of_cn_code(unreadable), None, "{unreadable:?}");
    }
}

#[test]
fn a_chapter_names_the_annex_ii_headings_inside_it_and_no_others() {
    let headings = annex_ii_headings_in_chapter("85");
    assert!(headings.contains(&"8516"), "{headings:?}");
    assert!(headings.contains(&"8517"), "{headings:?}");
    assert!(headings.iter().all(|h| h.starts_with("85")), "{headings:?}");
    assert!(annex_ii_headings_in_chapter("62").is_empty());
}

/// Annex I note (i): destruction is recycling, other recovery and disposal together. Shares
/// that cannot be right are added up all the same, past what one of them can hold.
#[test]
fn destruction_is_the_sum_of_its_three_shares() {
    assert_eq!(total_destruction_pct(50, 20, 5), 75);
    assert_eq!(total_destruction_pct(3, 0, 0), 3);
    assert_eq!(total_destruction_pct(u8::MAX, u8::MAX, u8::MAX), 765);
}
