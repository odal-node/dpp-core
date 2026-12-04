//! The table a report becomes.

use serde_json::json;

use super::common::*;
use crate::lint::lint_unsold_goods_report;
use crate::unsold_goods::annex_i::{AnnexITable, annex_i_table};
use crate::unsold_goods::{
    DiscardedQuantity, DisclosureScope, LegalEntityIdentifier, UnsoldGoodsReport,
};

/// Annex I, Section 2: every cell of the header, the columns, the row and the two
/// narrative rows, as the act words and formats it.
#[test]
fn a_report_is_presented_cell_by_cell() {
    let mut report = report();
    report.lines[0].reason_detail = Some("Water damage in transit".to_owned());
    let table = annex_i_table(&report);

    let header = &table.header;
    assert_eq!(header.entity_name.label, "Name of the legal entity (a)");
    assert_eq!(header.entity_name.value, "Example Retail Group SA");
    assert_eq!(
        header.identifier.label,
        "Identifier of the legal entity (b)"
    );
    assert_eq!(header.identifier.value, "LUB123456789");
    assert_eq!(header.identifier_type.label, "Type of identifier");
    assert_eq!(header.identifier_type.value, "EUID");
    assert_eq!(header.disclosure_type.label, "Type of disclosure (c)");
    assert_eq!(header.disclosure_type.value, "Standalone disclosure");
    assert!(header.undertakings.is_empty());
    assert_eq!(
        header.financial_year_start.label,
        "Financial year – start date"
    );
    assert_eq!(header.financial_year_start.value, "01/04/2027");
    assert_eq!(header.financial_year_end.label, "Financial year – end date");
    assert_eq!(header.financial_year_end.value, "31/03/2028");

    let headings: Vec<&str> = table.columns.iter().map(|c| c.heading.as_str()).collect();
    assert_eq!(
        headings,
        [
            "Product category (CN code) (d)",
            "Description (e)",
            "Number of units discarded (f)",
            "Total weight of units discarded (kg) (g)",
            "Packaging included in the weight of units discarded?",
            "Reason for discarding (h)",
            "Preparing for reuse (in %)",
            "Recycling (in %)",
            "Other recovery, e.g. energy recovery (in %)",
            "Disposal (in %)",
            "Total destruction (in %)",
            "Unknown (in %)",
        ]
    );

    assert_eq!(table.rows.len(), 1);
    assert_eq!(
        table.rows[0].cells(),
        [
            "6203",
            "Men's suits, ensembles, jackets and trousers",
            "1200",
            "430",
            "No",
            "Delegated Regulation (EU) 2026/296, Article 2, point (f): Water damage in transit",
            "20%",
            "50%",
            "20%",
            "5%",
            "75%",
            "5%",
        ]
    );

    assert_eq!(
        table.measures_taken.label,
        "Measures taken to prevent the destruction of unsold consumer products (i)"
    );
    assert_eq!(
        table.measures_taken.value,
        "Introduced pre-season demand forecasting."
    );
    assert_eq!(
        table.measures_planned.label,
        "Measures planned to prevent the destruction of unsold consumer products (j)"
    );
    assert_eq!(
        table.measures_planned.value,
        "Extending the donation window to twelve weeks."
    );
}

/// The columns of the act's "Destruction" group are recycling, other recovery,
/// disposal and total destruction; preparing for reuse and unknown sit under
/// "Waste treatment operations" alone.
#[test]
fn the_destruction_group_spans_four_columns_and_the_treatment_group_six() {
    let table = annex_i_table(&report());
    let groups: Vec<Vec<&str>> = table
        .columns
        .iter()
        .map(|c| c.groups.iter().map(String::as_str).collect())
        .collect();

    let treatment = vec!["Waste treatment operations (i)"];
    let destruction = vec!["Waste treatment operations (i)", "Destruction"];
    assert_eq!(
        groups,
        [
            vec![],
            vec![],
            vec![],
            vec![],
            vec![],
            vec![],
            treatment.clone(),
            destruction.clone(),
            destruction.clone(),
            destruction.clone(),
            destruction,
            treatment,
        ]
    );
}

/// Notes (f) and (g): an estimate is accompanied by `±`, a counted figure is not,
/// and the two figures are marked independently.
#[test]
fn an_estimated_figure_carries_the_marker_and_a_counted_one_does_not() {
    let mut report = report();
    report.lines[0].units_discarded = DiscardedQuantity::estimated(1_200);
    report.lines[0].weight_kg = DiscardedQuantity::measured(430);
    let mut other = line();
    other.units_discarded = DiscardedQuantity::measured(7);
    other.weight_kg = DiscardedQuantity::estimated(3);
    report.lines.push(other);

    let table = annex_i_table(&report);

    assert_eq!(table.rows[0].units_discarded, "±1200");
    assert_eq!(table.rows[0].weight_kg, "430");
    assert_eq!(table.rows[1].units_discarded, "7");
    assert_eq!(table.rows[1].weight_kg, "±3");
}

/// Note (c): a consolidated disclosure lists the subsidiaries or member
/// undertakings, in the order the report gives them, after the act's wording of
/// the option.
#[test]
fn a_consolidated_header_lists_its_undertakings() {
    let mut report = report();
    report.entity.scope = DisclosureScope::Consolidated {
        undertakings: vec!["Sub One SARL".to_owned(), "Sub Two GmbH".to_owned()],
    };
    let header = annex_i_table(&report).header;

    assert_eq!(
        header.disclosure_type.value,
        "Consolidated disclosure including the following subsidiaries or member undertakings:"
    );
    assert_eq!(header.undertakings, ["Sub One SARL", "Sub Two GmbH"]);
}

/// Note (b): where there is no EUID, "Other, namely:" is completed with the scheme.
#[test]
fn an_identifier_that_is_not_an_euid_names_its_scheme() {
    let mut report = report();
    report.entity.identifier = LegalEntityIdentifier::Other {
        scheme: "SE-Bolagsverket".to_owned(),
        value: "5560000000".to_owned(),
    };
    let header = annex_i_table(&report).header;

    assert_eq!(
        header.identifier_type.value,
        "Other, namely: SE-Bolagsverket"
    );
    assert_eq!(header.identifier.value, "5560000000");
}

/// Note (i): treatment that could not be established is "unknown", and neither it
/// nor preparing for reuse is destruction.
#[test]
fn a_line_with_unknown_treatment_shows_the_unknown_share_and_no_destruction() {
    let mut report = report();
    report.lines[0].treatment = split(0, 0, 0, 0, 100);
    let row = &annex_i_table(&report).rows[0];

    assert_eq!(row.unknown, "100%");
    assert_eq!(row.total_destruction, "0%");
    assert_eq!(
        (
            &row.preparing_for_reuse[..],
            &row.recycling[..],
            &row.other_recovery[..],
            &row.disposal[..]
        ),
        ("0%", "0%", "0%", "0%")
    );
}

/// Reported, not refused: a split that totals 105 is presented as disclosed, with
/// no share changed to make it add up, and the lint is what says it does not.
#[test]
fn a_split_that_does_not_total_100_is_presented_as_disclosed() {
    let mut report = report();
    report.lines[0].treatment = split(20, 50, 20, 5, 10);
    assert_eq!(report.lines[0].treatment.total_pct(), 105);

    let row = &annex_i_table(&report).rows[0];

    assert_eq!(
        [
            &row.preparing_for_reuse[..],
            &row.recycling[..],
            &row.other_recovery[..],
            &row.disposal[..],
            &row.total_destruction[..],
            &row.unknown[..],
        ],
        ["20%", "50%", "20%", "5%", "75%", "10%"]
    );
    assert!(
        lint_unsold_goods_report(&report)
            .iter()
            .any(|f| f.code == "unsold_goods.treatment_split_does_not_total_100"),
        "the lint, not the table, reports the split"
    );
}

/// Annex I, Section 2: "Additional lines may be added as necessary", and note (h)
/// asks for a line per reason. A row is made for each line, in the report's order,
/// and a report with no line has a table with none.
#[test]
fn a_row_is_made_for_each_line_in_the_reports_order() {
    let mut report = report();
    let mut second = line();
    second.description = "Second line".to_owned();
    report.lines.push(second);
    let table = annex_i_table(&report);
    assert_eq!(
        table
            .rows
            .iter()
            .map(|r| r.description.as_str())
            .collect::<Vec<_>>(),
        [
            "Men's suits, ensembles, jackets and trousers",
            "Second line"
        ]
    );

    report.lines.clear();
    assert!(annex_i_table(&report).rows.is_empty());
}

/// A row's cells run in the columns' order, and there are as many as columns.
#[test]
fn a_rows_cells_match_the_columns() {
    let table = annex_i_table(&report());
    assert_eq!(table.rows[0].cells().len(), table.columns.len());
}

/// A host may want the table as JSON: it serialises with camelCase keys and reads back.
#[test]
fn the_table_serialises_as_camel_case_json_and_reads_back() {
    let table = annex_i_table(&report());
    let value = serde_json::to_value(&table).expect("serialise");

    assert_eq!(
        value["header"]["financialYearStart"]["value"],
        json!("01/04/2027")
    );
    assert_eq!(value["rows"][0]["totalDestruction"], json!("75%"));
    assert_eq!(
        value["measuresTaken"]["value"],
        json!("Introduced pre-season demand forecasting.")
    );

    let back: AnnexITable = serde_json::from_value(value).expect("deserialise");
    assert_eq!(back, table);
}

/// Presenting a report changes nothing in it.
#[test]
fn presenting_leaves_the_report_unchanged() {
    let original: UnsoldGoodsReport = report();
    let copy = original.clone();
    let _ = annex_i_table(&copy);
    assert_eq!(copy, original);
}
