//! Every element the model names for a document is emitted or listed as omitted, and
//! no document carries a key the model does not name.

use std::collections::BTreeSet;

use dpp_domain::Passport;

use super::common::passport;
use crate::semantic::{AccessLevel, BatteryProjection, Subgroup, project_battery};

const PUB_CORE: &[&str] = &[
    "digitalProductPassportId",
    "uniqueProductIdentifier",
    "granularity",
    "dppStatus",
    "lastUpdate",
];

const PUB_BATTERY: &[&str] = &[
    "registrantIdentity",
    "manufacturerIdentification",
    "manufacturerPostalAddress",
    "manufacturerContactDetails",
    "batteryCategory",
    "batteryIdentification",
    "manufacturingPlace",
    "manufacturingDate",
    "batteryWeight",
    "batteryCapacity",
    "batteryChemistry",
    "hazardousSubstances",
    "extinguishingAgent",
    "criticalRawMaterials",
    "renewableContentShare",
    "minimalVoltage",
    "nominalVoltage",
    "maximumVoltage",
    "originalPowerCapability",
    "powerLimit",
    "notInUseTemperatureRange",
    "commercialWarrantyPeriod",
    "internalCellResistance",
    "internalPackResistance",
    "cycleLifeDischargeCRate",
    "separateCollectionSymbol",
    "chemicalSymbol",
    "euDeclarationOfConformity",
    "wasteBatteryPreventionManagementInfo",
];

const PUB_CYCLE_LIFE: &[&str] = &[
    "cycleLifeChargeCRate",
    "cycleLifeReferenceTest",
    "expectedLifetimeCycles",
    "initialRoundTripEnergyEfficiency",
    "roundTripEfficiencyAtHalfCycleLife",
];

const RES1: &[&str] = &[
    "detailedComposition",
    "sparePartReplacementDetails",
    "dismantlingInformation",
    "safetyMeasures",
];

const RES2: &[&str] = &["complianceTestReportResults"];

const RES3_BATTERY: &[&str] = &[
    "batteryStatus",
    "environmentalConditionHistogramSet",
    "negativeEvents",
    "numberOfChargingCycles",
    "numberOfDischargingCycles",
    "roundTripEnergyEfficiency",
    "roundTripEnergyEfficiencyFade",
    "stateOfChargeHistogram",
];

const RES3_PERFORMANCE: &[&str] = &[
    "capacityFade",
    "expectedLifetimeCyclesRest",
    "expectedLifetimeYears",
    "internalResistance",
    "internalResistanceIncrease",
    "powerCapability",
    "powerFade",
    "ratedCapacity",
];

/// The names the model gives one document, for one subgroup and level.
fn model_names(subgroup: Subgroup, level: AccessLevel) -> BTreeSet<&'static str> {
    let mut names = BTreeSet::new();
    // The model's shapes ask every level, the restricted ones included, for the
    // specification the document follows.
    names.insert("contentSpecificationIds");
    match level {
        AccessLevel::Pub => {
            names.extend(PUB_CORE);
            names.extend(PUB_BATTERY);
            if subgroup == Subgroup::Evb {
                names.insert("capacityExhaustionThreshold");
            }
            names.extend(PUB_CYCLE_LIFE);
        }
        AccessLevel::Res1 => names.extend(RES1),
        AccessLevel::Res2 => names.extend(RES2),
        AccessLevel::Res3 => {
            names.extend(RES3_BATTERY);
            names.extend(RES3_PERFORMANCE);
            match subgroup {
                Subgroup::Evb => {
                    names.insert("stateOfCertifiedEnergy");
                }
                Subgroup::Ind | Subgroup::Lmt => {
                    names.extend([
                        "ohmicResistance",
                        "remainingCapacity",
                        "remainingPowerCapability",
                        "remainingRoundTripEfficiency",
                        "selfDischargingRateSet",
                    ]);
                }
            }
        }
    }
    names
}

fn check(projection: &BatteryProjection) {
    for level in AccessLevel::ALL {
        let names = model_names(projection.subgroup, level);
        let object = projection.documents[&level]
            .as_object()
            .expect("a document is an object");
        let emitted: BTreeSet<&str> = object.keys().map(String::as_str).collect();
        // A whole element is listed by its own entry. An entry for one member of an
        // element leaves the element itself emitted or listed on its own account.
        let listed: BTreeSet<&str> = projection
            .omitted
            .iter()
            .filter(|o| o.level == level && !o.element.contains('.'))
            .map(|o| o.element)
            .collect();

        for key in &emitted {
            assert!(
                names.contains(key),
                "{} document carries `{key}`, which the model does not name for {:?}",
                level.key(),
                projection.subgroup
            );
            assert!(
                !listed.contains(key),
                "`{key}` is both emitted and listed as omitted at {}",
                level.key()
            );
        }
        for name in &names {
            assert!(
                emitted.contains(name) || listed.contains(name),
                "`{name}` is neither emitted nor listed at {} for {:?}",
                level.key(),
                projection.subgroup
            );
        }
    }
}

#[test]
fn every_model_element_of_each_subgroup_is_emitted_or_listed() {
    for category in ["ev", "industrial", "lmt"] {
        check(&project(&passport(category)));
    }
}

#[test]
fn each_subgroup_has_one_document_per_level() {
    for category in ["ev", "industrial", "lmt"] {
        let projection = project(&passport(category));
        assert_eq!(
            projection.documents.keys().copied().collect::<Vec<_>>(),
            AccessLevel::ALL.to_vec()
        );
    }
}

#[test]
fn the_passport_is_read_and_not_changed() {
    let passport: Passport = passport("ev");
    let before = serde_json::to_value(&passport).expect("serialises");
    let _ = project(&passport);
    assert_eq!(serde_json::to_value(&passport).expect("serialises"), before);
}

#[test]
fn the_same_passport_projects_to_the_same_documents() {
    let passport = passport("lmt");
    assert_eq!(project(&passport), project(&passport));
}

fn project(passport: &Passport) -> BatteryProjection {
    project_battery(passport).expect("the battery projects")
}
