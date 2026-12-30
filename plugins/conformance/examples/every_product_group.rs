//! Example: one passport of every product group, from its data to a signed public view.
//!
//! Run with: `just demo`, which builds the plugins first, or `just demo battery` for one
//! group. It ends in an error at the first step that does not hold, so a run that finishes
//! is also a check.
//!
//! The products are the documents that state every field their group has, in
//! `crates/dpp-domain/tests/fixtures/full-documents`. Nothing here is written for one group:
//! a new one needs its plugin and its document, and appears by itself.

// An example shows its result, so it prints.
#![allow(clippy::print_stdout)]

use dpp_aas::{AssetIdentity, build_aas_environment};
use dpp_crypto::jws::canonicalize;
use dpp_crypto::jws::signer::sign;
use dpp_crypto::jws::verifier::verify_jws_with_payload;
use dpp_crypto::keystore::{KeyBackend, MemoryKeyStore};
use dpp_digital_link::build_qr_url;
use dpp_domain::access::redact_passport;
use dpp_domain::compliance::{ComplianceFinding, ComplianceResult, ComplianceStatus};
use dpp_domain::{
    CredentialRole, DisclosureSet, Passport, PassportStatus, ProductGroupCatalog,
    ProductGroupDescriptor, personal_data_marks, validate_passport,
};
use dpp_plugin_traits::{
    METRIC_CO2E_SCORE, METRIC_RECYCLED_CONTENT_PCT, METRIC_REPAIRABILITY_INDEX,
};
use plugin_conformance::bindings::exports::odal::plugin::product_group::{
    Assessment, ComplianceStatus as Stated, Context, Finding, PluginError,
};
use plugin_conformance::{Plugin, compiled, product_groups, repository};
use serde_json::{Value, json};

type Outcome<T = ()> = Result<T, Box<dyn std::error::Error>>;

const RESOLVER: &str = "https://dpp.example.com";
const KEY: &str = "example-issuer";
/// The day every product here was placed on the market.
const PLACED: &str = "2027-02-17";

fn main() -> Outcome {
    let keys = MemoryKeyStore::new();
    keys.generate_key(KEY)?;
    let catalog = ProductGroupCatalog::new();
    let mut groups = product_groups();
    if let Some(wanted) = std::env::args().nth(1).filter(|name| !name.is_empty()) {
        if !groups.contains(&wanted) {
            return Err(format!("no group `{wanted}`. There is: {}", groups.join(", ")).into());
        }
        groups = vec![wanted];
    }
    for group in &groups {
        let descriptor = catalog.get(group).ok_or("a plugin for an unknown group")?;
        follow(descriptor, &keys).map_err(|e| format!("{group}: {e}"))?;
    }
    match groups.as_slice() {
        [group] => println!("The {group} passport went the whole way."),
        _ => println!("{} product groups went the whole way.", groups.len()),
    }
    Ok(())
}

fn follow(group: &ProductGroupDescriptor, keys: &dyn KeyBackend) -> Outcome {
    let version = &group.current_schema_version;
    println!("{} ({}, schema {version})", group.title, group.key);

    // The data becomes a draft, held to the schema of its group and to every other rule for
    // a passport that is written.
    let mut passport = draft(group)?;
    validate_passport(&passport)?;

    // The compiled plugin assesses it, as a host runs it.
    let plugin = Plugin::load(&compiled(&group.key), &group.key).map_err(|e| format!("{e:?}"))?;
    let data = data_of(&passport)?;
    let context = Context {
        law_in_force_on: Some(PLACED.to_owned()),
        schema_version: Some(version.clone()),
    };
    let (answer, _) = plugin.assess(&data.to_string(), &context)?;
    let assessment = answer.map_err(|e| format!("{e:?}"))?;
    show(&assessment);
    passport.attach_compliance_result(result_of(&assessment))?;

    // The same data without its identifier is refused, and the refusal names the field.
    let mut damaged = data;
    damaged
        .as_object_mut()
        .ok_or("the data is an object")?
        .remove("productIdentifier");
    let (answer, _) =
        plugin.call(|guest, store| guest.call_validate(store, &damaged.to_string(), &context))?;
    match answer {
        Err(PluginError::ValidationErrors(errors)) => {
            let fields: Vec<_> = errors.iter().map(|error| error.field.as_str()).collect();
            println!("  refused    without its identifier: {}", fields.join(", "));
        }
        other => return Err(format!("damaged data was not refused: {other:?}").into()),
    }

    // It gets its label and is published, which fixes its content.
    let label = build_qr_url(RESOLVER, &passport)?.ok_or("no label")?;
    println!("  published  {label}");
    passport.qr_code_url = Some(label);
    passport.transition_to(PassportStatus::Published)?;

    // Everybody sees the public view. An authority sees more.
    let public = serde_json::to_value(redact_passport(&passport, DisclosureSet::PUBLIC))?;
    let authority = passport
        .product_group
        .classes_for(&CredentialRole::MarketSurveillanceAuthority);
    let authority = serde_json::to_value(redact_passport(&passport, authority))?;
    let (seen, all) = (members(&public), members(&authority));
    if seen >= all {
        return Err(format!("the public sees {seen} fields and an authority {all}").into());
    }
    println!("  shown      {seen} fields to everybody, {all} to an authority");

    // The view is signed. The signature holds for it, and not for a changed one.
    let signature = sign(keys, KEY, &public, KEY)?;
    let signed = verify_jws_with_payload(&signature, &keys.load_key(KEY)?.public_key())?;
    let mut changed = public.clone();
    changed["productName"] = "Something else".into();
    let matches = |view: &Value| canonicalize(view).map(|text| text == signed);
    if !matches(&public)? || matches(&changed)? {
        return Err("the signature does not tell the view from a changed one".into());
    }
    println!("  signed     verified, and a changed name is noticed");

    let identity = AssetIdentity::from_passport(&passport).ok_or("no identity")?;
    let shell = build_aas_environment(&passport, identity, DisclosureSet::PUBLIC)?;
    println!("  exported   {} AAS submodels\n", shell.submodels.len());
    Ok(())
}

/// A draft with the full data of a group, as it arrives: JSON.
fn draft(group: &ProductGroupDescriptor) -> Outcome<Passport> {
    let file = repository()
        .join("crates/dpp-domain/tests/fixtures/full-documents")
        .join(format!("{}.json", group.key));
    let mut data: Value = serde_json::from_str(&std::fs::read_to_string(file)?)?;
    // The passport states this day, and the data of a group must not say another.
    data.as_object_mut()
        .ok_or("the data is an object")?
        .remove("placedOnMarketDate");
    // Of each field that could name a person, a passport says what is held about one.
    let marks = personal_data_marks(&group.key, &group.current_schema_version).unwrap_or_default();
    let nothing = json!({ "held": "nothing" });
    let personal_data: serde_json::Map<String, Value> = marks
        .into_iter()
        .map(|field| (field, nothing.clone()))
        .collect();
    Ok(serde_json::from_value(json!({
        "id": "0190a000-0000-7000-8000-000000000001",
        "productName": group.title,
        "productGroup": group.key,
        "manufacturer": {
            "name": "Example GmbH",
            "address": "Example Str. 1, 10115 Berlin",
            "country": "DE",
        },
        "facility": { "scheme": "gln", "value": "4012345000009", "name": "Plant 1", "country": "DE" },
        "materials": [],
        "granularity": "item",
        "batchId": "LOT-1",
        "carrierSerial": "SN-1",
        "status": "draft",
        "createdAt": "2027-02-01T00:00:00Z",
        "updatedAt": "2027-02-01T00:00:00Z",
        "placedOnMarketDate": PLACED,
        "schemaVersion": group.current_schema_version,
        "productGroupData": data,
        "personalData": personal_data,
    }))?)
}

/// What a host sends to a plugin: the data the passport holds, without the tag that names
/// its group.
fn data_of(passport: &Passport) -> Outcome<Value> {
    let mut data = serde_json::to_value(&passport.product_group_data)?;
    data.as_object_mut()
        .ok_or("the data is an object")?
        .remove("productGroup");
    Ok(data)
}

fn show(assessment: &Assessment) {
    println!("  assessed   {:?}", status(assessment.status));
    for metric in &assessment.metrics {
        println!("             {} = {}", metric.name, metric.value);
    }
    for finding in &assessment.violations {
        println!("             violation: {}", finding.message);
    }
    for finding in &assessment.warnings {
        println!("             warning: {}", finding.message);
    }
}

/// What the passport keeps of an assessment.
fn result_of(assessment: &Assessment) -> ComplianceResult {
    let metric = |name: &str| {
        let mut metrics = assessment.metrics.iter();
        metrics.find(|m| m.name == name).map(|m| m.value)
    };
    let kept = |findings: &[Finding]| {
        let findings = findings.iter();
        findings
            .map(|f| ComplianceFinding::new(&f.code, &f.field, &f.message))
            .collect()
    };
    ComplianceResult {
        co2e_score: metric(METRIC_CO2E_SCORE),
        repairability_index: metric(METRIC_REPAIRABILITY_INDEX),
        recycled_content_pct: metric(METRIC_RECYCLED_CONTENT_PCT),
        compliance_status: status(assessment.status),
        violations: kept(&assessment.violations),
        warnings: kept(&assessment.warnings),
        ..ComplianceResult::default()
    }
}

fn status(stated: Stated) -> ComplianceStatus {
    match stated {
        Stated::Compliant => ComplianceStatus::Compliant,
        Stated::NonCompliant => ComplianceStatus::NonCompliant,
        Stated::NotAssessed => ComplianceStatus::NotAssessed,
        Stated::PassthroughNoValidation => ComplianceStatus::PassthroughNoValidation,
        Stated::NotImplemented => ComplianceStatus::NotImplemented,
    }
}

/// How many members a JSON value has, at every depth.
fn members(value: &Value) -> usize {
    match value {
        Value::Object(object) => object.len() + object.values().map(members).sum::<usize>(),
        Value::Array(items) => items.iter().map(members).sum(),
        _ => 0,
    }
}
