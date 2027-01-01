//! `dpp-domain` — EU Digital Product Passport domain types and port traits.
//!
//! The dependency root of the DPP workspace: any crate here may depend on it,
//! and it depends only on `dpp-rules` (pure regulatory rules). Not every crate
//! does — `dpp-rules`, `dpp-crypto`, `dpp-calc`, `dpp-vocab`, `dpp-plugin-traits`
//! and `dpp-plugin-sdk` stand on their own, which is why a Wasm product-group
//! plugin never links this crate.
//!
//! No I/O, no async, no HTTP, no database drivers — pure domain logic only.

/// The version of `dpp-core` this build was compiled against.
///
/// All core crates share one version (lockstep), so this crate's version is the
/// workspace's. A consumer cannot otherwise discover it: `CARGO_PKG_VERSION`
/// resolves to the *calling* crate. Platforms embedding this library record it
/// alongside their own version so a compliance determination can be traced to
/// the code that computed it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod access;
pub mod calendar;
pub mod catalog;
pub mod compliance;
pub mod credential;
pub mod disclosure;
pub mod document;
pub mod eol;
pub mod error;
pub mod facility;
pub mod field_error;
pub mod graph;
pub mod identifier;
pub mod instrument;
pub mod lint;
pub mod localized_text;
pub mod manufacturer;
pub mod material;
pub mod operator;
pub mod passport;
pub mod passthrough;
pub mod personal_data;
pub mod plausibility;
pub mod ports;
pub mod product;
pub mod product_group;
pub mod schemas;
pub mod seal;
pub mod status;
#[cfg(test)]
mod test_support;
pub mod transfer;
pub mod trusted_list;
pub mod unsold_goods;
pub mod validation;

#[cfg(feature = "bundle")]
pub use calendar::ScheduleBundleError;
pub use calendar::{
    BundleOrigin, ObligationCalendar, ObligationEvent, ObligationKind, ScheduleConflict,
};
pub use catalog::{
    CatalogError, Granularity, ProductGroupCatalog, ProductGroupDescriptor, RegulatoryStatus,
    RetentionBasis,
};
pub use instrument::{
    CustomerPersonalData, DateBasis, Instrument, InstrumentBinding, InstrumentCatalog,
    InstrumentKind, InstrumentRef, InstrumentStatus, ObligationDate, PassportObligation,
    PersonalDataStorage, RecordedBasis,
};

pub use crate::{
    credential::{PassportCredential, PassportCredentialSubject, SignedCredential},
    disclosure::{Audience, CredentialRole, Disclosure, DisclosureSet, PASSPORT_FIELD_DISCLOSURE},
    document::{DocumentList, DocumentListError, DocumentReference, DocumentReferenceError},
    identifier::{
        ActorIdentifier, ActorIdentifierError, ActorPosition, CnCategory, CnCategoryError,
        CommodityCode, CommodityCodeError, DeclaredCommodityCode, Gln, GlnAi, GlnError, Gtin,
        GtinError, Icd, ProductIdentifier, ProductIdentifierError, gs1_check_digit,
    },
    lint::{lint_product_group_data, run_lint_pack},
    localized_text::{LocalizedText, LocalizedTextError},
    operator::{
        OperatorRole, ResponsibilityBasis, ResponsibleOperator, ResponsibleOperatorSnapshot,
    },
    passport::{
        CarrierLevel, CarrierQualifier, DppStatus, FacilitySnapshot, GranularityConflict,
        ManufacturerInfo, MaterialEntry, PASSPORT_PROOF_FIELDS, PASSPORT_WIRE_KEYS, Passport,
        PassportHeader, PassportHeaderError, PassportId, PassportView, RETENTION_MUTABLE_FIELDS,
        passport_iri,
    },
    personal_data::{HeldOutside, LawfulBasis, PersonalDataRecordId, PersonalDataStatement},
    plausibility::{LintFinding, LintResult, LintSeverity},
    product::ProductIdentity,
    product_group::{
        AluminiumData, AluminiumProductionRoute, AsWritten, BatteryChemistries,
        BatteryChemistriesError, BatteryChemistry, BatteryData, BatteryStatus, BatteryType,
        CarbonFootprint, CarbonFootprintByStage, CarbonFootprintClass, CarbonFootprintClassError,
        CarbonFootprintDeclaration, CarbonFootprintReview, CarbonFootprintReviewType,
        ChemicalSymbols, ChemicalSymbolsError, ConstructionData, DetergentData, DeviceType,
        DueDiligenceOperatorScope, DynamicPerformance, EarlierWords, ElectronicsData,
        EnergyEfficiencyClass, EnvironmentalReading, ExpectedLifetime, FibreEntry, FurnitureData,
        HarmfulEvents, HazardSymbol, HazardousSubstance, Histogram, HistogramBin, HistogramError,
        HistogramRangeUnit, HistogramValueUnit, LifecycleStage, MaterialComposition, MattressData,
        ProductGroup, ProductGroupData, RepairCriterion, RepairabilityScore, SelfDischargeRate,
        SelfDischargeReading, SelfDischargeUnit, StateOfChargeHistogram, StateOfChargeReading,
        StateOfHealth, SteelData, SteelProductionRoute, SurfactantEntry, SvhcSubstance,
        SystemBoundary, TemperatureHistogram, TemperatureRange, TextileData, ToyData, TyreData,
        UnmodelledPayload, UsageHistory, WasteBatteryManagement,
    },
    status::PassportStatus,
    transfer::{
        ChainReadError, TransferChain, TransferError, TransferEvidenceRef, TransferReason,
        TransferRecord, TransferStatus,
    },
    // The unsold-goods disclosure, whose shape is fixed by Impl. Reg. (EU)
    // 2026/2 Annex I — see `unsold_goods`.
    unsold_goods::{
        DiscardReason, DiscardedProductLine, DiscardedQuantity, DisclosingEntity, DisclosureScope,
        FinancialYear, LegalEntityIdentifier, UnsoldGoodsReport, WasteTreatmentSplit,
    },
};

pub use error::DppError;
pub use field_error::{FieldError, ValidationErrors};

#[cfg(not(target_arch = "wasm32"))]
pub use validation::{
    BatchValidationItem, ProductGroupValidator, ProductGroupValidatorRegistry, batch_errors,
    check_personal_data, personal_data_marks, validate_passport, validate_product_group_data,
    validate_product_group_data_batch, validate_product_group_data_with_registry,
    validate_raw_product_group_data,
};

pub use product_group::{
    battery_recycled_chemistry_conflicts, validate_battery_operating_temp,
    validate_fibre_composition, validate_surfactants, validate_svhc_substances,
};
pub use unsold_goods::{unsold_goods_annex_vii_heading, unsold_goods_cn_depth_is_correct};

pub use compliance::{
    ComplianceError, ComplianceErrorKind, ComplianceFinding, ComplianceResult, ComplianceStatus,
    gate_determination,
};
pub use ports::archive::{ArchiveReceipt, ArchivedVersion, ArchivedVersionPort};
pub use ports::backup::{
    BackupCopyPort, BackupReceipt, BackupStatus, BackupVerification, GhostBackup,
};
pub use ports::compliance::{ComplianceRegistry, ComplianceStrategy};
pub use ports::passport_repo::PROTECTED_PATCH_FIELDS;
pub use ports::personal_data::{
    ErasureReceipt, HeldRecord, HeldSummary, PersonalDataPort, PersonalDataRecord,
};
pub use ports::registry_sync::{
    GhostRegistrySync, RegistrationRequest, RegistryRecord, RegistryStatus, RegistrySyncPort,
    SubmissionAcknowledgement, SubmissionConfirmation, SubmissionLookup, SubmissionReport,
    TransferReport,
};

pub use passthrough::{
    PassthroughBatteryStrategy, PassthroughRegistry, PassthroughTextileStrategy,
};

/// Compile-checks this crate's README examples.
///
/// A README example is a public claim about the API, and nothing else in the
/// build compiles one. Without this, a README can advertise a function that
/// does not exist — which is exactly what happened before this harness landed.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
