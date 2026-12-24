//! Known schema/read boundary differences checked by the integer parity tests.

use std::collections::BTreeSet;

use semver::{Version, VersionReq};

use super::walker::{BoundaryDirection, KnownBoundaryMismatch};

/// Existing schema/read boundary differences; an entry that stops occurring is stale.
pub(super) const KNOWN_BOUNDARY_MISMATCHES: &[KnownBoundaryMismatch] = &[
    KnownBoundaryMismatch {
        group: "battery",
        path: "recycledContentReportingYear",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The schema caps the year at 2100, but its u16 read accepts 2101.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "expectedLifetimeYears",
        direction: BoundaryDirection::SchemaAcceptsTypedReadRejects,
        reason: "The schema has no maximum, but its u32 field cannot read 4294967296.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.disassemblyDepth.backCover",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.disassemblyDepth.battery",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.disassemblyDepth.chargingPort",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.disassemblyDepth.displayAssembly",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.disassemblyDepth.foldingMechanism",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.disassemblyDepth.frontCamera",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.disassemblyDepth.mechanicalButton",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.disassemblyDepth.microphone",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.disassemblyDepth.rearCamera",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.disassemblyDepth.speaker",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.fasteners.backCover",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.fasteners.battery",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.fasteners.chargingPort",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.fasteners.displayAssembly",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.fasteners.foldingMechanism",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.fasteners.frontCamera",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.fasteners.mechanicalButton",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.fasteners.microphone",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.fasteners.rearCamera",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.fasteners.speaker",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.repairInformation",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.softwareUpdates",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.spareParts",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.tools.backCover",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.tools.battery",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.tools.chargingPort",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.tools.displayAssembly",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.tools.foldingMechanism",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.tools.frontCamera",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.tools.mechanicalButton",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.tools.microphone",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.tools.rearCamera",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "electronics",
        path: "repairabilityIndexInputs.tools.speaker",
        direction: BoundaryDirection::TypedReadAcceptsSchemaRejects,
        reason: "The typed u8 read does not enforce the schema's maximum score of 5.",
    },
    KnownBoundaryMismatch {
        group: "textile",
        path: "expectedWashCycles",
        direction: BoundaryDirection::SchemaAcceptsTypedReadRejects,
        reason: "The schema has no maximum, but its u32 field cannot read 4294967296.",
    },
    KnownBoundaryMismatch {
        group: "textile",
        path: "priorUseCycles",
        direction: BoundaryDirection::SchemaAcceptsTypedReadRejects,
        reason: "The schema has no maximum, but its u32 field cannot read 4294967296.",
    },
    KnownBoundaryMismatch {
        group: "textile",
        path: "repairCount",
        direction: BoundaryDirection::SchemaAcceptsTypedReadRejects,
        reason: "The schema has no maximum, but its u32 field cannot read 4294967296.",
    },
];

/// A known difference that holds only in the shipped versions its semver requirement names.
///
/// Listed separately from `KNOWN_BOUNDARY_MISMATCHES`, whose entries hold in every shipped version.
/// A later version that regresses the same path is not excused by an entry that names only older
/// versions.
pub(super) struct VersionedBoundaryMismatch {
    pub(super) group: &'static str,
    pub(super) path: &'static str,
    pub(super) direction: BoundaryDirection,
    /// The shipped versions the disagreement holds in, as a semver requirement.
    pub(super) versions: &'static str,
    pub(super) reason: &'static str,
}

/// Battery fields that carry no `maximum` before v2.12.0, which declares 4294967295 for them. Their
/// typed read is `u32`, so the schema accepts 4294967296 where the typed read refuses it.
pub(super) const KNOWN_VERSIONED_BOUNDARY_MISMATCHES: &[VersionedBoundaryMismatch] = &[
    VersionedBoundaryMismatch {
        group: "battery",
        path: "commercialWarrantyPeriodMonths",
        direction: BoundaryDirection::SchemaAcceptsTypedReadRejects,
        versions: "<2.12.0",
        reason: "The schema has no maximum before v2.12.0, but its u32 field cannot read 4294967296.",
    },
    VersionedBoundaryMismatch {
        group: "battery",
        path: "dynamicPerformance.expectedLifetimeCycles",
        direction: BoundaryDirection::SchemaAcceptsTypedReadRejects,
        versions: "<2.12.0",
        reason: "The schema has no maximum before v2.12.0, but its u32 field cannot read 4294967296.",
    },
    VersionedBoundaryMismatch {
        group: "battery",
        path: "expectedLifetime.harmfulEvents.deepDischargeEvents",
        direction: BoundaryDirection::SchemaAcceptsTypedReadRejects,
        versions: "<2.12.0",
        reason: "The schema has no maximum before v2.12.0, but its u32 field cannot read 4294967296.",
    },
    VersionedBoundaryMismatch {
        group: "battery",
        path: "expectedLifetimeCycles",
        direction: BoundaryDirection::SchemaAcceptsTypedReadRejects,
        versions: "<2.12.0",
        reason: "The schema has no maximum before v2.12.0, but its u32 field cannot read 4294967296.",
    },
    VersionedBoundaryMismatch {
        group: "battery",
        path: "usageHistory.chargeDischargeCycles",
        direction: BoundaryDirection::SchemaAcceptsTypedReadRejects,
        versions: "<2.12.0",
        reason: "The schema has no maximum before v2.12.0, but its u32 field cannot read 4294967296.",
    },
];

/// Integer paths whose materialised base the version's own schema refuses, so no probe can be
/// judged on them: `(group, version, path, reason)`. Asserted exactly in both directions.
pub(super) const INTEGER_UNFIXTURABLE: &[(&str, &str, &str, &str)] = &[];

/// A known disagreement from either table. A plain entry holds in every shipped version.
pub(super) struct Known {
    pub(super) group: &'static str,
    pub(super) path: &'static str,
    pub(super) direction: BoundaryDirection,
    pub(super) versions: VersionReq,
    pub(super) reason: &'static str,
}

pub(super) fn known_entries() -> Vec<Known> {
    let plain = KNOWN_BOUNDARY_MISMATCHES.iter().map(|known| Known {
        group: known.group,
        path: known.path,
        direction: known.direction,
        versions: VersionReq::STAR,
        reason: known.reason,
    });
    let versioned = KNOWN_VERSIONED_BOUNDARY_MISMATCHES
        .iter()
        .map(|known| Known {
            group: known.group,
            path: known.path,
            direction: known.direction,
            versions: VersionReq::parse(known.versions).expect("a valid semver requirement"),
            reason: known.reason,
        });
    plain.chain(versioned).collect()
}

/// Whether a known entry covers a disagreement at this group, version, direction and path.
pub(super) fn covers(
    known: &[Known],
    group: &str,
    version: &Version,
    direction: BoundaryDirection,
    path: &str,
) -> bool {
    known.iter().any(|entry| {
        entry.group == group
            && entry.path == path
            && entry.direction == direction
            && entry.versions.matches(version)
    })
}

/// Problems with the tables' own shape: an entry with no reason, or listed twice.
pub(super) fn table_shape_problems() -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    for known in known_entries() {
        if known.reason.is_empty() {
            problems.push(format!("{} at {} has no reason", known.group, known.path));
        }
        if !seen.insert((
            known.group,
            known.direction,
            known.path,
            known.versions.to_string(),
        )) {
            problems.push(format!("{} at {} is listed twice", known.group, known.path));
        }
    }
    problems
}
