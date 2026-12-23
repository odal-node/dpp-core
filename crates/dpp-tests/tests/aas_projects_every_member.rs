//! What an audience may see of a passport is in its Asset Administration Shell.
//!
//! A typed mapper writes each member by hand, so a member added to the type later was not
//! written and nobody was told: textile had lost twelve that way. Here every member the
//! audience is shown has to have an element, for the document of each product group that
//! states every field its group has.

use std::collections::BTreeSet;
use std::path::Path;

use dpp_aas::{AasSubmodel, AssetIdentity, build_aas_environment};
use dpp_domain::access::redact_passport;
use dpp_domain::{Audience, Passport, ProductGroupCatalog};
use serde_json::{Value, json};

/// The battery members that do not project, each a document, a contact, a legacy figure or
/// usage history and not technical data. `battery.rs` in `dpp-aas` gives the reasons.
const NOT_TECHNICAL_DATA: &str = "\
carbonFootprintDeclaration, componentPartNumbers, detailedComposition, \
dueDiligenceAssurances, dueDiligenceOperatorScope, euDeclarationOfConformity, euDeclarationOfConformityDocument, \
internalResistanceMohm, markingInformation, roundTripEfficiencyPct, safetyMeasures, \
safetyMeasuresDocument, separateCollectionSymbolApplied, sparePartsContacts, \
sparePartsDocument, testReportDocument, testReportResults, usageHistory, \
wasteBatteryInformation, wasteBatteryManagement";

fn passport(group: &str, data: Value) -> Passport {
    let version = ProductGroupCatalog::new()
        .current_schema_version(group)
        .expect("a known group")
        .to_owned();
    serde_json::from_value(json!({
        "id": "01931e4b-0000-7000-8000-000000000001",
        "productName": "Every field",
        "productGroup": group,
        "manufacturer": {
            "name": "Example GmbH",
            "address": "Example Str. 1, 10115 Berlin",
            "country": "DE",
            "didWebUrl": "https://example.com/.well-known/did.json",
            "registeredTradeName": "Example",
            "registeredTradeMark": "EXAMPLE",
            "electronicAddress": "https://example.com/contact",
            "website": "https://example.com",
            "email": "info@example.com",
            "telephone": "+49 30 000000",
            "identifier": { "scheme": "gs1", "ai": "417", "gln": "4012345000009" },
        },
        "facility": {
            "scheme": "gln", "value": "4012345000009", "name": "Plant 1", "country": "DE",
        },
        "materials": [],
        "status": "draft",
        "createdAt": "2027-03-01T00:00:00Z",
        "updatedAt": "2027-03-01T00:00:00Z",
        "schemaVersion": version,
        "productGroupData": data,
    }))
    .unwrap_or_else(|e| panic!("{group}: {e}"))
}

/// The names of the elements that stand directly in one submodel.
fn elements(submodel: &AasSubmodel) -> BTreeSet<&str> {
    let elements = submodel.submodel_elements.iter();
    elements.map(|element| element.id_short()).collect()
}

fn members(value: &Value) -> impl Iterator<Item = &str> {
    let object = value.as_object().expect("an object");
    object
        .iter()
        .filter(|(_, member)| !member.is_null())
        .map(|(name, _)| name.as_str())
}

#[test]
fn every_member_an_audience_may_see_has_an_element() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../dpp-domain/tests/fixtures/full-documents");
    let mut followed = 0;
    for entry in std::fs::read_dir(dir).expect("the full documents") {
        let path = entry.expect("an entry").path();
        let group = path.file_stem().unwrap().to_str().unwrap().to_owned();
        let data = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let passport = passport(&group, data);
        for audience in [
            Audience::Public,
            Audience::LegitimateInterest,
            Audience::Authority,
        ] {
            let shown = serde_json::to_value(redact_passport(&passport, audience)).unwrap();
            let identity = AssetIdentity::from_passport(&passport).expect("an identifier");
            let shell = build_aas_environment(&passport, identity, audience).expect("a shell");
            let submodel = |id_short: &str| {
                let found = shell.submodels.iter().find(|s| s.id_short == id_short);
                elements(found.expect("the submodel"))
            };

            let of_the_group = elements(shell.submodels.last().expect("a submodel"));
            let missing: Vec<&str> = members(&shown["productGroupData"])
                .filter(|name| !["productGroup", "productIdentifier"].contains(name))
                .filter(|name| !of_the_group.contains(name))
                .collect();
            let mut expected: Vec<&str> = Vec::new();
            if group == "battery" {
                expected = NOT_TECHNICAL_DATA.split(", ").collect();
                expected.retain(|name| shown["productGroupData"].get(name).is_some());
            }
            assert_eq!(missing, expected, "{group}, {audience:?}");

            let of_the_maker = submodel("ManufacturerInformation");
            for name in members(&shown["manufacturer"]) {
                assert!(of_the_maker.contains(name), "{group}, {audience:?}: {name}");
            }
            assert_eq!(
                of_the_maker.contains("facility"),
                shown.get("facility").is_some(),
                "{group}, {audience:?}"
            );
            assert!(submodel("ProductIdentification").contains("productIdentifier"));
        }
        followed += 1;
    }
    assert_eq!(followed, 11);
}
