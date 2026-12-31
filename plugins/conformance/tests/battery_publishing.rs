//! What the battery plugin says of publishing, against the check that decides it.
//!
//! The plugin tells the author of a draft what its publishing will be refused for, and
//! `Passport::check_mandatory_content` refuses it. The rules have one home, which both read,
//! and each of the two still decides by itself when to ask them and what counts as absent. An
//! author who follows a finding that is wrong states data nobody asked for, and one who is
//! told nothing learns of it on the day the passport is due.

use std::collections::BTreeSet;

use dpp_domain::{DppError, Passport, ProductGroupData};
use plugin_conformance::bindings::exports::odal::plugin::product_group::Context;
use plugin_conformance::{Plugin, compiled, repository};
use serde_json::{Value, json};

/// A battery with every field stated, without the day it was placed on the market: that is
/// on the passport here.
fn full_battery() -> Value {
    let file = repository().join("crates/dpp-domain/tests/fixtures/full-documents/battery.json");
    let text = std::fs::read_to_string(&file).expect("the full document of a battery");
    let mut battery: Value = serde_json::from_str(&text).expect("JSON");
    let fields = battery.as_object_mut().expect("an object");
    fields.remove("placedOnMarketDate");
    battery
}

fn passport(battery: &Value, placed: Option<&str>) -> Passport {
    let mut record = json!({
        "id": "0190a000-0000-7000-8000-000000000001",
        "productName": "Battery",
        "productGroup": "battery",
        "manufacturer": { "name": "Example GmbH", "address": "Example Str. 1, Berlin" },
        "materials": [],
        "status": "draft",
        "createdAt": "2027-01-01T00:00:00Z",
        "updatedAt": "2027-01-01T00:00:00Z",
        "schemaVersion": dpp_domain::ProductGroupCatalog::new()
            .current_schema_version("battery")
            .expect("a battery has a schema"),
        "productGroupData": battery,
    });
    if let Some(day) = placed {
        record["placedOnMarketDate"] = day.into();
    }
    serde_json::from_value(record).unwrap_or_else(|e| panic!("{e}: {battery}"))
}

/// The fields a first publish is refused for. Of several that can each meet one point, the
/// first stands for all.
fn refused(passport: &Passport) -> BTreeSet<String> {
    match passport.check_mandatory_content() {
        Ok(()) => BTreeSet::new(),
        Err(DppError::Validation(refusal)) => refusal
            .errors
            .into_iter()
            .map(|error| {
                let field = error.field.trim_start_matches('/');
                let field = field.strip_prefix("productGroupData/").unwrap_or(field);
                field.replace('/', ".")
            })
            .collect(),
        Err(other) => panic!("not a refusal: {other}"),
    }
}

/// The fields the plugin says a first publish will be refused for.
fn announced(plugin: &Plugin, passport: &Passport, placed: Option<&str>) -> BTreeSet<String> {
    // As a host sends it: what the passport holds, and not what was typed.
    let mut data = serde_json::to_value(&passport.product_group_data).expect("JSON");
    data.as_object_mut()
        .expect("an object")
        .remove("productGroup");
    let context = Context {
        law_in_force_on: placed.map(str::to_owned),
        schema_version: None,
    };
    let assessment = plugin
        .assess(&data.to_string(), &context)
        .expect("an answer this host takes")
        .0
        .unwrap_or_else(|e| panic!("{e:?}: {data}"));
    let mut fields = BTreeSet::new();
    for warning in assessment.warnings {
        let Some(what) = warning.code.strip_prefix("battery.annex_xiii.") else {
            continue;
        };
        if what == "mandatory_content_incomplete" {
            let (_, list) = warning.message.rsplit_once(": ").expect("a list of fields");
            fields.extend(list.split(", ").map(|field| {
                let first = field.trim_start_matches("one of ").split(" / ").next();
                first.expect("a field").to_owned()
            }));
        } else {
            let field = what
                .strip_suffix("_not_applicable")
                .or_else(|| what.strip_suffix("_missing"))
                .or_else(|| what.strip_suffix("_false"))
                .unwrap_or_else(|| panic!("a finding this test does not know: {what}"));
            fields.insert(field.to_owned());
        }
    }
    fields
}

/// `battery` as it is, once more for each field without it, or with nothing in it, and once with
/// each yes answered with no. Those a passport cannot hold are left out: they are refused before
/// either side is asked.
fn variants(battery: &Value) -> Vec<(String, Value)> {
    let mut variants = vec![("as it is".to_owned(), battery.clone())];
    for (name, value) in battery.as_object().expect("an object") {
        let mut without = battery.clone();
        without.as_object_mut().expect("an object").remove(name);
        variants.push((format!("without {name}"), without));
        for nothing in [json!(" "), json!({}), json!([])] {
            let mut empty = battery.clone();
            empty[name] = nothing.clone();
            variants.push((format!("{name} = {nothing}"), empty));
        }
        if value == true {
            let mut denied = battery.clone();
            denied[name] = false.into();
            variants.push((format!("{name} = false"), denied));
        }
        for item in value.as_object().into_iter().flat_map(|items| items.keys()) {
            let mut without = battery.clone();
            let items = without[name].as_object_mut().expect("an object");
            items.remove(item);
            variants.push((format!("without {name}.{item}"), without));
        }
    }
    variants.retain(|(_, battery)| {
        // Text can say another product group, or a chemistry of one blank. The one is no
        // battery, and the plugin refuses the other.
        battery["productGroup"] == "battery"
            && battery["batteryChemistry"] != " "
            && serde_json::from_value::<ProductGroupData>(battery.clone()).is_ok()
    });
    variants
}

#[test]
fn the_plugin_announces_what_publishing_refuses_and_nothing_else() {
    let plugin = Plugin::load(&compiled("battery"), "battery").expect("a plugin this host runs");
    let days = [
        None,
        Some("2027-02-17"),
        Some("2027-02-18"),
        Some("2028-08-17"),
        Some("2028-08-18"),
    ];
    let (mut refusals, mut publishable, mut differences) = (0, 0, Vec::new());
    for battery_type in [
        "ev",
        "lmt",
        "industrial",
        "portable",
        "starting-lighting-ignition",
    ] {
        for capacity in [None, Some(2.0), Some(60.0)] {
            for placed in days {
                let mut everything = full_battery();
                everything["batteryType"] = battery_type.into();
                everything["ratedCapacityKwh"] = capacity.into();
                // What it may not state is refused, so a battery with every field is never
                // publishable, and one without these fields has to be.
                let mut allowed = everything.clone();
                for field in refused(&passport(&everything, placed)) {
                    allowed.as_object_mut().expect("an object").remove(&field);
                }
                for start in [everything, allowed] {
                    for (change, battery) in variants(&start) {
                        let passport = passport(&battery, placed);
                        let refused = refused(&passport);
                        let announced = announced(&plugin, &passport, placed);
                        if refused.is_empty() {
                            publishable += 1;
                        } else {
                            refusals += 1;
                        }
                        if refused != announced {
                            differences.push(format!(
                                "{battery_type}, {capacity:?} kWh, placed {placed:?}, {change}: \
                                 refused for {:?} and not announced, announced {:?} and not refused",
                                refused.difference(&announced).collect::<Vec<_>>(),
                                announced.difference(&refused).collect::<Vec<_>>(),
                            ));
                        }
                    }
                }
            }
        }
    }
    println!("{publishable} publishable, {refusals} refused");
    assert!(publishable > 1000 && refusals > 1000);
    assert!(
        differences.is_empty(),
        "{} differences, the first of them:\n{}",
        differences.len(),
        differences[..differences.len().min(20)].join("\n")
    );
}

/// Batteries with many gaps at once, of every status and with every declaration on due
/// diligence. What is missing changes what else is asked, and one gap at a time never shows it.
#[test]
fn the_plugin_and_publishing_agree_on_batteries_put_together_by_chance() {
    let plugin = Plugin::load(&compiled("battery"), "battery").expect("a plugin this host runs");
    let full = full_battery();
    // The same batteries on every run: a failure can be looked at again.
    let mut state = 0x2023_1542_u64;
    let mut chance = |below: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % below
    };
    let mut pick = |from: &[Value]| {
        let at = chance(from.len() as u64);
        from[usize::try_from(at).expect("a small number")].clone()
    };
    let (mut refusals, mut publishable) = (0, 0);
    for round in 0..6000 {
        let mut battery = full.clone();
        // Few gaps in some, and in others hardly anything but gaps.
        let gaps = round % 10;
        let ten: Vec<Value> = (0..10).map(Value::from).collect();
        // Only of these two is each member owed by itself. Another block without a member is
        // mostly one that no battery can hold.
        for block in ["dynamicPerformance", "wasteBatteryManagement"] {
            for item in full[block].as_object().expect("an object").keys() {
                if pick(&ten).as_i64() < Some(gaps) {
                    let members = battery[block].as_object_mut().expect("an object");
                    members.remove(item);
                }
            }
        }
        for name in full.as_object().expect("an object").keys() {
            if pick(&ten).as_i64() < Some(gaps) {
                battery.as_object_mut().expect("an object").remove(name);
            }
        }
        for always in [
            "productGroup",
            "productIdentifier",
            "nominalVoltageV",
            "nominalCapacityAh",
        ] {
            battery[always] = full[always].clone();
        }
        battery["batteryChemistry"] = pick(&[
            json!(["lithiumIonLFP"]),
            json!(["lithiumIonNMC", "lithiumIonLFP"]),
            json!(["leadAcid"]),
            // As a passport from before v3.0.0 has it.
            json!("NMC"),
        ]);
        battery["batteryType"] = pick(&[
            "ev".into(),
            "lmt".into(),
            "industrial".into(),
            "portable".into(),
            "starting-lighting-ignition".into(),
        ]);
        battery["ratedCapacityKwh"] = pick(&[Value::Null, 0.5.into(), 2.0.into(), 2.01.into()]);
        battery["batteryStatus"] = pick(&[
            Value::Null,
            "original".into(),
            "repurposed".into(),
            "reused".into(),
            // As a passport from before v3.0.0 has it.
            "re-used".into(),
            "remanufactured".into(),
            "waste".into(),
        ]);
        battery["dueDiligenceOperatorScope"] = pick(&[
            Value::Null,
            "subject".into(),
            "belowTurnoverThreshold".into(),
        ]);
        let placed = pick(&[
            Value::Null,
            "2020-01-01".into(),
            "2027-02-17".into(),
            "2027-02-18".into(),
            "2028-08-17".into(),
            "2028-08-18".into(),
            "2036-08-18".into(),
        ]);
        let passport = passport(&battery, placed.as_str());
        let refused = refused(&passport);
        let announced = announced(&plugin, &passport, placed.as_str());
        assert_eq!(
            refused, announced,
            "round {round}, placed {placed}: {battery}"
        );
        if refused.is_empty() {
            publishable += 1;
        } else {
            refusals += 1;
        }
    }
    println!("{publishable} publishable, {refusals} refused");
    assert!(
        publishable > 1500 && refusals > 1500,
        "{publishable} and {refusals}"
    );
}
