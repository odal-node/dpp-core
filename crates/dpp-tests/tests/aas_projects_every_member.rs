//! What an audience may see of a passport is in its Asset Administration Shell.
//!
//! A typed mapper writes each member by hand, so a member added to the type later was not
//! written and nobody was told: textile had lost twelve that way. Here every member the
//! audience is shown has to have an element, for the document of each product group that
//! states every field its group has.

use std::collections::BTreeSet;
use std::path::Path;

use dpp_aas::{AasDataType, AasSubmodel, AasSubmodelElement, AssetIdentity, build_aas_environment};
use dpp_domain::access::redact_passport;
use dpp_domain::schemas::VersionedSchemaRegistry;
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

/// The document of each product group that states every field its group has.
fn documents() -> Vec<(String, Value)> {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../dpp-domain/tests/fixtures/full-documents");
    let paths = std::fs::read_dir(dir).expect("the full documents");
    paths
        .map(|entry| {
            let path = entry.expect("an entry").path();
            let group = path.file_stem().unwrap().to_str().unwrap().to_owned();
            let data = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            (group, data)
        })
        .collect()
}

/// The members a schema declares as a date or an instant, at any depth.
fn dates_of(schema: &Value, name: &str, out: &mut BTreeSet<(String, String)>) {
    if let Some(format @ ("date" | "date-time")) = schema["format"].as_str() {
        out.insert((name.to_owned(), format.to_owned()));
    }
    match schema {
        Value::Object(members) => {
            for (key, member) in members {
                dates_of(member, key, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| dates_of(item, name, out)),
        _ => {}
    }
}

/// Every property of a submodel, at any depth, with its type.
fn properties<'a>(elements: &'a [AasSubmodelElement], out: &mut Vec<(&'a str, &'a AasDataType)>) {
    for element in elements {
        match element {
            AasSubmodelElement::Property(p) => out.push((&p.id_short, &p.value_type)),
            AasSubmodelElement::SubmodelElementCollection(c) => properties(&c.value, out),
            _ => {}
        }
    }
}

/// The type each date a document states has to have in the export, at any depth.
fn stated_dates(
    value: &Value,
    dates: &BTreeSet<(String, String)>,
    out: &mut Vec<(String, AasDataType)>,
) {
    match value {
        Value::Object(members) => {
            for (name, member) in members {
                let is = |format: &str| dates.contains(&(name.clone(), format.to_owned()));
                if member.is_string() && is("date") {
                    out.push((name.clone(), AasDataType::Date));
                } else if member.is_string() && is("date-time") {
                    out.push((name.clone(), AasDataType::DateTime));
                }
                stated_dates(member, dates, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| stated_dates(item, dates, out)),
        _ => {}
    }
}

/// The schema of a group says which of its members are dates. A reader of the export has
/// only the type of the element to tell them from text by. Each date that is stated has an
/// element of its own, so that one that is lost is not hidden by another of its name.
#[test]
fn every_date_has_the_type_of_one() {
    let registry = VersionedSchemaRegistry::new();
    let mut documents = documents();
    // The full document has the health of a vehicle's battery. That of a stationary one
    // holds instants, inside a list.
    let (group, mut stationary) = documents
        .iter()
        .find(|(group, _)| group == "battery")
        .cloned()
        .expect("a battery");
    stationary["stateOfHealth"] = json!({
        "parameterSet": "stationaryOrLmt",
        "remainingCapacityPct": 90.0,
        "selfDischargeRatePctPerMonth": 1.5,
        "selfDischargeRateSeries": [
            { "recordedAt": "2027-06-01T08:00:00Z", "value": 1.5, "unit": "percentPerMonth" },
            { "recordedAt": "2027-07-01T08:00:00Z", "value": 1.6, "unit": "percentPerMonth" },
        ],
    });
    documents.push((group, stationary));

    let mut seen = BTreeSet::new();
    for (group, data) in documents {
        let passport = passport(&group, data);
        let version = passport.schema_version.parse().expect("a version");
        let schema = registry.get(&group, &version).expect("a schema");
        let schema: Value = serde_json::from_str(schema).expect("a schema is JSON");
        let mut dates = BTreeSet::new();
        dates_of(&schema, "", &mut dates);

        for audience in [Audience::LegitimateInterest, Audience::Authority] {
            let mut shown =
                serde_json::to_value(redact_passport(&passport, audience.disclosure_set()))
                    .unwrap();
            let data = shown["productGroupData"].as_object_mut().expect("data");
            if group == "battery" {
                data.retain(|name, _| !NOT_TECHNICAL_DATA.split(", ").any(|not| not == name));
            }
            let mut stated = Vec::new();
            stated_dates(&shown["productGroupData"], &dates, &mut stated);

            let identity = AssetIdentity::from_passport(&passport).expect("an identifier");
            let shell = build_aas_environment(&passport, identity, audience.disclosure_set())
                .expect("a shell");
            let mut found = Vec::new();
            let of_the_group = shell.submodels.last().expect("a submodel");
            properties(&of_the_group.submodel_elements, &mut found);
            let mut found: Vec<(String, AasDataType)> = found
                .into_iter()
                .filter(|(name, _)| dates.iter().any(|(date, _)| date == name))
                .map(|(name, value_type)| (name.to_owned(), value_type.clone()))
                .collect();
            stated.sort_by(|a, b| a.0.cmp(&b.0));
            found.sort_by(|a, b| a.0.cmp(&b.0));
            assert_eq!(found, stated, "{group}, {audience:?}");
            seen.extend(stated.into_iter().map(|(name, _)| name));
        }
    }
    let seen: Vec<&str> = seen.iter().map(String::as_str).collect();
    assert_eq!(
        seen,
        [
            "firmwareUpdateUntil",
            "manufacturingDate",
            "placedOnMarketDate",
            "putIntoServiceDate",
            "recordedAt"
        ]
    );
}

#[test]
fn every_member_an_audience_may_see_has_an_element() {
    let mut followed = 0;
    for (group, data) in documents() {
        let passport = passport(&group, data);
        for audience in [
            Audience::Public,
            Audience::LegitimateInterest,
            Audience::Authority,
        ] {
            let shown = serde_json::to_value(redact_passport(&passport, audience.disclosure_set()))
                .unwrap();
            let identity = AssetIdentity::from_passport(&passport).expect("an identifier");
            let shell = build_aas_environment(&passport, identity, audience.disclosure_set())
                .expect("a shell");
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
