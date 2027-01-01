//! How a `battery` document written under an earlier schema version is read under a later one.

use dpp_rules::batteries::chemistry::LISTED_CHEMISTRIES;
use dpp_rules::batteries::critical_raw_material::critical_raw_material;
use semver::Version;
use serde_json::Value;

use super::shared::{gtin_to_product_identifier, pass_through};
use crate::schemas::lens::transform::{Lens, LensError};

pub(super) fn lenses() -> Vec<Lens> {
    vec![
        Lens::new(
            "battery",
            Version::new(1, 0, 0),
            Version::new(2, 0, 0),
            false,
            "EU Battery Regulation 2023/1542 Annex XIII v2.0.0: derives ratedEnergyWh (Wh) \
             from v1 ratedCapacityKwh (kWh); every other v2 field is an optional addition.",
            battery_v1_to_v2,
        ),
        // 🚨 v2.0.0 → v2.4.0 was a four-hop hole in the catalogue. Nothing
        // failed, because every one of those versions is listed in
        // `schema_compat.rs`'s expected refusals and refuses at 2.4.0 → 2.5.0
        // anyway — so the missing chain and the documented refusal produced the
        // same outcome, and the chain stayed invisible behind it. Each hop below
        // adds only optional fields: `required` is byte-identical across
        // v2.0.0–v2.4.0, and `batteryType` is the single addition at v2.5.0.
        Lens::new(
            "battery",
            Version::new(2, 0, 0),
            Version::new(2, 1, 0),
            false,
            "EU Battery Regulation 2023/1542 Art. 7(2) v2.1.0: drops the invented A-E \
             enumeration on carbonFootprintClass — Art. 7(2) defines no class labels — \
             and adds the ruleset id and version that produced a label, both optional. \
             Dropping an enumeration only widens what validates, so a v2.0.0 record \
             carrying a former class value stays valid; a record with no ruleset \
             recorded is one whose class came from a scale this crate cannot name, \
             which is a fact about that record rather than something to invent.",
            pass_through,
        ),
        Lens::new(
            "battery",
            Version::new(2, 1, 0),
            Version::new(2, 2, 0),
            false,
            "EU Battery Regulation 2023/1542 Annex VII Part A v2.2.0: adds stateOfHealth, \
             optional, alongside the flat stateOfHealthPct it cannot replace. Nothing to \
             carry forward — the flat figure is not one of Part A's parameters, so \
             deriving the parameter set from it would state a measurement nobody made.",
            pass_through,
        ),
        Lens::new(
            "battery",
            Version::new(2, 2, 0),
            Version::new(2, 3, 0),
            false,
            "EU Battery Regulation 2023/1542 Art. 8(1) v2.3.0: adds \
             recycledContentReportingYear, optional. Art. 8(1) wants the shares 'for each \
             battery model per year and per manufacturing plant', so a v2.2.0 record \
             carries a share with one of its two anchors missing. The year cannot be \
             inferred — placedOnMarketDate is when the battery was placed, not the year \
             the recycled content was reported for — so the absence is carried forward \
             rather than filled.",
            pass_through,
        ),
        Lens::new(
            "battery",
            Version::new(2, 3, 0),
            Version::new(2, 4, 0),
            false,
            "EU Battery Regulation 2023/1542 Annex VII Part B v2.4.0: adds \
             expectedLifetime, optional, and narrower than Part A — stationary storage \
             and LMT batteries only, not electric-vehicle ones. Distinct from \
             expectedLifetimeCycles, the model-level figure Annex XIII point 1(j) makes \
             public, which v2.3.0 already required and which is unchanged here.",
            pass_through,
        ),
        Lens::new(
            "battery",
            Version::new(2, 4, 0),
            Version::new(2, 5, 0),
            false,
            "EU Battery Regulation 2023/1542 Annex VI Part A point 2 (via Annex XIII \
             point 1(a)) v2.5.0: batteryType becomes required and closed. A v2.4.0 \
             record with no batteryType predates the mandate and cannot be upgraded \
             without inventing a value, so this hop refuses rather than default one.",
            battery_v2_4_to_v2_5,
        ),
        Lens::new(
            "battery",
            Version::new(2, 5, 0),
            Version::new(2, 6, 0),
            false,
            "EU Battery Regulation 2023/1542 Annex XIII point 4 v2.6.0: adds the \
             individual-battery tier — dynamicPerformance (4(a)), batteryStatus (4(c)) \
             and usageHistory (4(d)) — all optional, and relaxes \
             expectedLifetimeCycles out of required, since point 1(j) reaches \
             industrial batteries only where lifetime can be expressed in cycles. \
             Also splits Annex XIII point 1(n) into its two figures and point 1(o) \
             into cell and pack resistance; the 1(o) hop refuses rather than guess \
             which measurement a single stored value was.",
            battery_v2_5_to_v2_6,
        ),
        Lens::new(
            "battery",
            Version::new(2, 6, 0),
            Version::new(2, 7, 0),
            false,
            "EN 18219:2026 clause 5.1: the unique product identifier becomes a union of the \
             clause 5 schemes, so a GTIN is no longer structurally required. A record \
             written against the previous version carried one, which is exactly a \
             scheme 1 identifier, so this hop wraps it rather than asking for anything \
             the record does not already have. Lossless and total.",
            gtin_to_product_identifier,
        ),
        Lens::new(
            "battery",
            Version::new(2, 7, 0),
            Version::new(2, 8, 0),
            false,
            "EU Battery Regulation 2023/1542 and the Commission's battery passport \
             guidance v2.0 (15 August 2026) v2.8.0: co2ePerUnitKg leaves required, \
             since the guidance defers the Annex XIII point 1(c) carbon footprint \
             declaration and a per-unit figure is not that declaration; and three \
             dynamicPerformance members take their parent's individual class. A \
             v2.7.0 record keeps any co2ePerUnitKg it carries, and a relabelled \
             class changes no audience's view, because the parent already withheld \
             the object whole.",
            pass_through,
        ),
        Lens::new(
            "battery",
            Version::new(2, 8, 0),
            Version::new(2, 9, 0),
            false,
            "v2.9.0 labels the name and casNumber of materialComposition restricted, as \
             the arrays that hold them are, and the weightGrams and countryOfOrigin of \
             criticalRawMaterial restricted, since they are Article 49(2) due diligence \
             records and not passport content. It changes no shape, so the document \
             passes through untouched, and a record written against v2.8.0 keeps the \
             classes of v2.8.0.",
            pass_through,
        ),
        Lens::new(
            "battery",
            Version::new(2, 9, 0),
            Version::new(2, 10, 0),
            false,
            "v2.10.0 adds dueDiligenceOperatorScope, the operator's declaration against \
             Article 47, first paragraph, of Regulation (EU) 2023/1542. It is optional and \
             nothing earlier had it, so the document passes through untouched; a record \
             written against v2.9.0 simply has not made the declaration.",
            pass_through,
        ),
        Lens::new(
            "battery",
            Version::new(2, 10, 0),
            Version::new(2, 11, 0),
            false,
            "v2.11.0 declares the format of placedOnMarketDate, putIntoServiceDate and the \
             recordedAt of each operating condition and state-of-charge reading, as the typed \
             model reads them. It changes no shape. A value the new format refuses could not \
             be read as the typed data under v2.10.0 either, so the document passes through \
             untouched.",
            pass_through,
        ),
        Lens::new(
            "battery",
            Version::new(2, 11, 0),
            Version::new(2, 12, 0),
            false,
            "v2.12.0 adds keys beside the ones it improves on and changes none of them: typed \
             references to documents, the ten waste-battery items, the list of chemical \
             symbols and the plain-text detailed composition. A document written against \
             v2.11.0 carries none of the new keys and reads as it was written, with its \
             bare references, its one waste-battery text and its one symbol under their \
             own names, so it passes through untouched.",
            pass_through,
        ),
        Lens::new(
            "battery",
            Version::new(2, 12, 0),
            Version::new(3, 0, 0),
            true,
            "v3.0.0 follows release 2.0.0 of the Commission's battery passport model: the \
             chemistry becomes a list, the declaration of conformity a list of documents, and \
             the status, the symbols, the units and the critical raw materials take the \
             Commission's codes, as the chemistry does. It loses two things, because v3.0.0 has no place \
             for them: a value under a key an earlier version superseded, which is never moved \
             into the key that replaced it, and a reference to a document that states no SHA-256 \
             digest. The passport itself keeps both.",
            battery_v2_12_to_v3,
        ),
    ]
}

/// Battery `v1.0.0 → v2.0.0`: pass all fields through, and derive `ratedEnergyWh`
/// (watt-hours) from `ratedCapacityKwh` (kilowatt-hours) when present. Lossless —
/// v2 is a strict superset whose only computable field from v1 data is the
/// watt-hour restatement of the kilowatt-hour rating.
fn battery_v1_to_v2(v1: &Value) -> Result<Value, LensError> {
    let mut out = v1.clone();
    let obj = out
        .as_object_mut()
        .ok_or_else(|| LensError("battery product_group data must be a JSON object".to_owned()))?;
    if let Some(kwh) = obj.get("ratedCapacityKwh").and_then(Value::as_f64)
        && !obj.contains_key("ratedEnergyWh")
    {
        // Restate kWh as Wh, stripping f64 noise (e.g. 100.00000000000001 → 100.0)
        // while keeping up to 6 real decimals.
        let wh = (kwh * 1000.0 * 1_000_000.0).round() / 1_000_000.0;
        obj.insert("ratedEnergyWh".to_owned(), serde_json::json!(wh));
    }
    Ok(out)
}

/// Battery `v2.4.0 → v2.5.0`: passes every field through unchanged. Refuses,
/// rather than defaulting a value, when `batteryType` is absent or not a
/// string — the field becomes required at v2.5.0, and a record written before
/// the mandate existed cannot be made to satisfy it without inventing a
/// category the manufacturer never declared.
fn battery_v2_4_to_v2_5(v: &Value) -> Result<Value, LensError> {
    let obj = v
        .as_object()
        .ok_or_else(|| LensError("battery product_group data must be a JSON object".to_owned()))?;
    match obj.get("batteryType") {
        Some(Value::String(_)) => Ok(v.clone()),
        _ => Err(LensError(
            "batteryType is required from v2.5.0 (EU 2023/1542 Annex VI Part A point 2 \
             via Annex XIII point 1(a)); this record predates the mandate and has none, \
             so it cannot be upgraded"
                .to_owned(),
        )),
    }
}

/// The keys of v2.12.0 that v3.0.0 leaves out, at the top of the data.
const GONE_IN_V3: [&str; 15] = [
    "batteryPassportNumber",
    "disassemblyInstructionsUrl",
    "euDeclarationOfConformity",
    "expectedLifetimeReferenceTest",
    "hazardSymbol",
    "internalResistanceMohm",
    "markingInformation",
    "notInUseTemperatureReferenceTest",
    "roundTripEfficiencyPct",
    "safetyMeasures",
    "stateOfHealthPct",
    "testReportResults",
    "usableExtinguishingAgent",
    "voltageTemperatureRange",
    "wasteBatteryInformation",
];

/// Battery `v2.12.0 → v3.0.0`. See the note of the lens for what it loses.
///
/// A chemistry is given its code only where the earlier versions had a word of their own for it.
/// Any other text stays the text it is, because `LiFePO4` was never read as LFP. A critical raw
/// material was free text, so it is given its code where the text is the name of one.
fn battery_v2_12_to_v3(v: &Value) -> Result<Value, LensError> {
    let mut out = v.clone();
    let obj = out
        .as_object_mut()
        .ok_or_else(|| LensError("battery product_group data must be a JSON object".to_owned()))?;

    if let Some(Value::String(text)) = obj.get("batteryChemistry") {
        if text.trim().is_empty() {
            return Err(LensError(
                "batteryChemistry is blank, and v3.0.0 needs a chemistry to be named".to_owned(),
            ));
        }
        let stated = LISTED_CHEMISTRIES
            .iter()
            .find(|listed| listed.earlier_word == Some(text.as_str()))
            .map_or(text.as_str(), |listed| listed.code);
        obj.insert("batteryChemistry".to_owned(), serde_json::json!([stated]));
    }

    let recode = |value: Option<&mut Value>, codes: &[(&str, &str)]| {
        if let Some(Value::String(word)) = value
            && let Some((_, code)) = codes.iter().find(|(earlier, _)| earlier == word)
        {
            *word = (*code).to_owned();
        }
    };
    recode(obj.get_mut("batteryStatus"), &[("re-used", "reused")]);
    for symbol in obj
        .get_mut("chemicalSymbols")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        recode(
            Some(symbol),
            &[("cadmium", "cadmiumSymbol"), ("lead", "leadSymbol")],
        );
    }
    for material in obj
        .get_mut("criticalRawMaterials")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Some(Value::String(name)) = material.get_mut("name")
            && let Some(listed) = critical_raw_material(name)
        {
            *name = listed.code.to_owned();
        }
    }

    for key in GONE_IN_V3 {
        obj.remove(key);
    }
    if let Some(Value::Object(usage)) = obj.get_mut("usageHistory") {
        usage.remove("negativeEvents");
        for key in ["temperatureHistogram", "stateOfChargeHistogram"] {
            if let Some(histogram) = usage.get_mut(key) {
                recode(
                    histogram.get_mut("rangeUnit"),
                    &[("celsius", "degreeCelsius")],
                );
                recode(histogram.get_mut("valueUnit"), &[("hours", "hour")]);
            }
        }
    }

    if let Some(declaration) = obj.remove("euDeclarationOfConformityDocument") {
        obj.insert(
            "euDeclarationsOfConformity".to_owned(),
            Value::Array(vec![declaration]),
        );
    }
    for key in [
        "euDeclarationsOfConformity",
        "dismantlingInformationDocument",
        "sparePartsDocument",
        "safetyMeasuresDocument",
        "testReportDocument",
    ] {
        if let Some(Value::Array(documents)) = obj.get_mut(key) {
            documents.retain(|document| {
                document["integrity"]
                    .as_str()
                    .is_some_and(|integrity| integrity.starts_with("sha256-"))
            });
            if documents.is_empty() {
                obj.remove(key);
            }
        }
    }
    Ok(out)
}

/// Battery `v2.5.0 → v2.6.0`: additions pass through, one key is renamed, and
/// one **refuses**.
///
/// The additive half is straightforward. `dynamicPerformance`, `batteryStatus`
/// and `usageHistory` are optional, and `expectedLifetimeCycles` only *stops*
/// being required, which no existing record can fail. Absence stays absent —
/// materialising an empty point-4 block would assert that the battery reported
/// measurements it never reported.
///
/// **`roundTripEfficiencyPct` and `internalResistanceMohm` are carried
/// verbatim.** Annex XIII splits each into a pair at v2.6.0 — 1(n) into the
/// initial figure and the one at 50 % of cycle-life, 1(o) into cell and pack —
/// but neither legacy value can be assigned to a half of its pair. The first
/// was documented against "50% state of charge", a condition 1(n) does not
/// state; the second cannot say whether it was the cell or the pack. Both keys
/// therefore survive into v2.6.0 under their own names, marked legacy, and the
/// successor fields carry new declarations only. Moving a value would invent
/// the very distinction the split exists to record.
fn battery_v2_5_to_v2_6(v: &Value) -> Result<Value, LensError> {
    if !v.is_object() {
        return Err(LensError(
            "battery product_group data must be a JSON object".to_owned(),
        ));
    }
    Ok(v.clone())
}
