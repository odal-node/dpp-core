# DPP Semantics: Release 2.0.0

**Release date:** 17 December 2026

This repository contains the semantic specifications of the EU Digital Product Passport (DPP). They define the information a passport contains, the meaning of each data element and the rules a passport has to meet before it can be registered.

Each specification is published as a set of artefacts:

- **JSON-LD contexts**, which map the JSON keys of a passport to their meaning in the vocabularies.
- **JSON Schemas**, which check the structure of a passport: data types, mandatory fields and formats.
- **SHACL shapes**, which check the business rules once the passport is read as linked data.
- **Controlled vocabularies**, which define every data element, the allowed code lists and the validation error codes.

The artefacts of release 2.0.0 are published under `https://repository.product-passport.ec.europa.eu/semantics/`, following the same folder structure as this folder. They are published under the Creative Commons Attribution 4.0 International licence (CC BY 4.0).

Release 2.0.0 is a major version. It changes the structure of several data elements, so passports created for earlier versions must be adapted before they can be validated against it. Section 2 describes what changed and why.

## How the repository is organised

Specifications are organised in three levels. The core applies to every product. Each product adds its own data elements. A product subgroup adds the rules that only apply to it.

| Level | Path | Content |
|---|---|---|
| Core | `core/<SemVer>/` | Data elements common to every product |
| Product | `products/<product>/<SemVer>/` | Data elements common to one product |
| Product subgroup | `products/<product>/subgroups/<subgroup>/<SemVer>/` | Data elements and rules specific to a subgroup of a product |

`<SemVer>` is the version number in `X.Y.Z` format, for example `core/2.0.0/`. See [Versioning](#versioning) below.

Every version folder has the same layout:

- `contexts/`: JSON-LD contexts
- `schemas/`: JSON Schemas, one per access view: `pub` (public) and `res1`, `res2`, `res3` (restricted views)
- `shapes/`: SHACL shapes, one per access view
- `vocabs/`: controlled vocabularies and error codes
- `tests/conforms/`: example passports that pass validation

### Versioning

Versions follow [Semantic Versioning](https://semver.org/) with the format `X.Y.Z`:

- **X (major):** a breaking change. Passports valid for the previous version may need to be adapted, for example when a mandatory field is removed or a datatype changes.
- **Y (minor):** a backward-compatible addition, such as a new optional field or a new concept in a vocabulary.
- **Z (patch):** a backward-compatible fix, such as a corrected definition or label.

A published version is never changed. Corrections and new requirements always go into a new version.

---

## 1. Content Specification IDs

A passport states which specifications it follows in `contentSpecificationIds`. From release 2.0.0 onwards it must list three identifiers: the **core**, the **product** and the **product subgroup**. The registry uses them to select the artefacts that validate the passport.

| contentSpecificationId | Scope |
|---|---|
| `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0` | Core (all products) |
| `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0` | Batteries |
| `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/evb/2.0.0` | Batteries, electric vehicle batteries (EVB) |
| `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/ind/2.0.0` | Batteries, industrial batteries (IND) |
| `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/lmt/2.0.0` | Batteries, light means of transport batteries (LMT) |

For example, a passport for an electric vehicle battery declares:

```json
"contentSpecificationIds": [
  "https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0",
  "https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0",
  "https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/evb/2.0.0"
]
```

---

## 2. Changes in release 2.0.0

### Structure and identifiers

- Artefact URIs now start with `https://repository.product-passport.ec.europa.eu/semantics/`, for example `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0`. Earlier versions keep their original URIs.
- `product` becomes `products` and `subgroup` becomes `subgroups`, in the repository folders and in every artefact URI. Earlier versions keep their original paths.
- A passport must now declare the core, product and subgroup identifiers. The battery category has to match the declared subgroup.
- Every vocabulary and SHACL file now states its own version (`owl:versionIRI`, `owl:versionInfo`, `dct:created`, `dct:modified`). This shows which release each file belongs to.
- JSON-LD contexts import each other with absolute URIs instead of relative paths. They now resolve in the same way wherever they are used.
- Data elements defined as lists now stay lists when a passport is expanded and compacted in JSON-LD, also when they contain a single value. In previous versions such a list could become a single value. The passport then failed the JSON Schema validation.

### Core data elements

- `lastUpdate` is renamed to `lastUpdated`.
- `uniqueProductIdentifier` must be a URI (for example `https://…` or `urn:…`) of at least 8 characters, without spaces, as required by the unique product identifier standard.
- Values taken from a controlled vocabulary are now given as their code instead of the full URI. This applies to every coded value, including units. Passports are shorter and easier to produce.
- A multilingual text can now be given in several languages.

| Previous version | Version 2.0.0 |
|---|---|
| `"dppStatus": "https://repository.product-passport.ec.europa.eu/core/vocabs/instance-status#validStatus"` | `"dppStatus": "validStatus"` |
| `"unit": "https://repository.product-passport.ec.europa.eu/core/vocabs/measurement-unit#ampereHour"` | `"unit": "ampereHour"` |

### Battery data elements

- `manufacturingCity` becomes `manufacturingLocality`, in line with the wording of the battery passport guidance (locality, region and country).
- `manufacturingCountry` now uses the two-letter country codes of ISO 3166-1 alpha-2, for example `"ES"`.
- `batteryChemistry` is now a list of entries with a `value` and, when needed, an `otherValue`. `otherValue` is required only when the value is `otherChemistry`. In any other case it must not be given.
- The data elements that point to a document (`euDeclarationOfConformity`, `sparePartReplacementDetails`, `dismantlingInformation`, `safetyMeasures`, `complianceTestReportResults`) are now lists, so a passport can link several documents, for example one per language. Each document must include a `checksum`, so its integrity can be verified.
- `numberOfChargingCycles` and `numberOfDischargingCycles` are merged into `numberOfChargingAndDischargingCycles` which hold a single, up-to-date number instead of a list.
- `selfDischargingRateSet` is removed. `selfDischargingRate` is now a list of measurements, each with its own value, unit (`percentPerYear`) and date, so the passport can show how the rate evolves over time.
- `stateOfChargeHistogram` can occur only once.
- `commercialWarrantyPeriod` and `expectedLifetimeYears` are now measurements with a value and a unit (`month` and `year`). The value must be greater than 0 and can have decimals.
- The `valueRange` of `minimalVoltage`, `nominalVoltage`, `maximumVoltage` and `powerLimit` is optional. It remains mandatory for `notInUseTemperatureRange`.
- `wasteBatteryPreventionManagementInfo` is now a multilingual string, and it could occur more than one time.
- `manufacturerEmail` is now an email address (for example `info@example.com`) instead of a `mailto:` URI.
- As indicated in the Guidance Document, at the responsibility of the registrar, some fields can be left without a value, possibly under certain conditions:
  - `hazardousSubstances`: when the battery contains no hazardous substances.
  - `stateOfCertifiedEnergy`, `remainingCapacity`, `numberOfChargingAndDischargingCycles`, `negativeEvents`, `environmentalConditionHistogramSet` and `stateOfChargeHistogram`: for new batteries.
  - `remainingPowerCapability`, `remainingRoundTripEfficiency`, `selfDischargingRate` and `ohmicResistance`: for new batteries, or where a value cannot be provided.
  - `roundTripEnergyEfficiency` and `roundTripEnergyEfficiencyFade`: when not applicable.
- Some data elements must not be given for a subgroup, because they don't apply to it:
  - EVB: `remainingCapacity`, `remainingPowerCapability`, `remainingRoundTripEfficiency`, `selfDischargingRate` and `ohmicResistance`.
  - IND and LMT: `stateOfCertifiedEnergy` and `capacityExhaustionThreshold`.
- New data point `voluntaryData` to provide voluntary product data, without introducing or altering legally defined meanings or requirements.

| Previous version                                                                                                                    | Version 2.0.0 |
|-------------------------------------------------------------------------------------------------------------------------------------|---|
| `"manufacturingCountry": "ESP"`                                                                                                     | `"manufacturingCountry": "ES"` |
| `"batteryChemistry": ["…#lithiumIonLCO"]`                                                                                           | `"batteryChemistry": [{ "value": "lithiumIonLCO" }, { "value": "otherChemistry", "otherValue": "Lithium Iron Phosphate" }]` |
| `"numberOfChargingCycles": [42], "numberOfDischargingCycles": [41]`                                                                 | `"numberOfChargingAndDischargingCycles": 42` |
| `"commercialWarrantyPeriod": 24`                                                                                                    | `"commercialWarrantyPeriod": { "value": 24, "unit": "month" }` |
| `"expectedLifetimeYears": 3`                                                                                                        | `"expectedLifetimeYears": { "value": 3, "unit": "year" }` |
| `"selfDischargingRateSet": { "selfDischargingRate": [{ "value": 45, "unit": "…#percent" }], "recordedTime": "2026-03-01T00:00:00Z" }` | `"selfDischargingRate": [{ "value": 45, "unit": "percentPerYear", "recordedTime": "2026-03-01T00:00:00Z" }]` |
| `"wasteBatteryPreventionManagementInfo": { "endUserRoleInWastePrevention": { "en-IE": "End users should avoid ..." } }`             | `"wasteBatteryPreventionManagementInfo": { "en-IE": "End users should avoid ..." }` |
| `"manufacturerEmail": "mailto:info@example.com"` | `"manufacturerEmail": "info@example.com"` |


A linked document in version 2.0.0:

```json
"sparePartReplacementDetails": [{
  "resourceTitle": "Spare part replacements",
  "contentType": "application/pdf",
  "url": "https://example.com/docs/spare-parts-0001",
  "language": "en-GB",
  "checksum": {
    "algorithm": "spdx:checksumAlgorithm_sha256",
    "checksumValue": "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
  }
}]
```

### Validation

- A passport must be a JSON object. Any other JSON value (a text, a number, a list) is rejected in every access view.
- Units and observed characteristics are checked against their controlled vocabularies.
- `lastUpdated` and `recordedTime` must include a time zone, for example `2025-08-22T03:12:00Z` or `2025-08-22T05:12:00+02:00`.
- Histogram values (`binValue`) must not be negative.
- `criticalRawMaterials` and `powerLimit`, when given, must contain at least one item.
- JSON Schema validation now returns the DPP error codes. The error messages are updated to the new rules.
- Some regular expressions in the JSON Schemas have been corrected.

### Vocabularies

- `measurement-unit`: new units `percentPerYear`, `month` and `year`.
- `critical-raw-material`: new value `none`, for batteries that contain no critical raw material.
- `battery-chemistry`: new value `otherChemistry`, for batteries that contain other values not included in the vocabulary.
- `voluntary-data-vocabulary`: new vocabulary to encode `voluntaryData`.
- `core-vocabulary`: `lastUpdate` is replaced by `lastUpdated`.
- `common-vocabulary`: new term `otherValue`.
- `battery-vocabulary`:
  - New terms: `manufacturingLocality` and `numberOfChargingAndDischargingCycles`.
  - Removed terms: `manufacturingCity`, `selfDischargingRateSet`, `numberOfChargingCycles` and `numberOfDischargingCycles`, and the terms that made up `wasteBatteryPreventionManagementInfo` (`batteryLabelSymbolMeaning`, `batterySubstancesImpact`, `endUserRoleInSeparateCollection`, `endUserRoleInWastePrevention`, `preparationForRepurposingFacilities`, `preparationForReuseFacilities`, `separateCollectionPoints`, `takeBackCollectionPoints`, `wasteBatterySafetyInstructions` and `wasteBatteryTreatmentFacilities`), now a single multilingual text.
- `battery-error-code`: removed `SEM-BAT-MSG-047` to `050`, `052` to `055`, `057`, `058`, `078` and `084`; new `SEM-BAT-MSG-092`.
- `common-error-code`: new `SEM-COM-MSG-014`.
- Editorial corrections: duplicated statements removed, one concept scheme per vocabulary and some definitions reviewed.

### Examples

The example passports in `tests/conforms/` reflect all the changes above and can be used as a reference when updating existing passports.

---

## 3. Artefacts included in release 2.0.0

The tables below list every artefact in the release, grouped by content specification.

- **File** opens the artefact in this repository. The folder link opens the whole specification.
- **Identifier** is the URI used to reference the artefact. It resolves once the release is published in the repository.
- **Version** is the version declared inside the artefact.

### Core

Content specification: `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0`  
Folder in this repository: [core/2.0.0/](core/2.0.0)

| Type | File | Identifier | Version |
|---|---|---|---|
| JSON-LD context | [core-context.jsonld](core/2.0.0/contexts/core-context.jsonld) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/contexts/core-context.jsonld` | 2.0.0 |
| JSON Schema | [common.schema.json](core/2.0.0/schemas/common.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/schemas/common.schema.json` | 2.0.0 |
| JSON Schema | [core.schema.json](core/2.0.0/schemas/core.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/schemas/core.schema.json` | 2.0.0 |
| SHACL shapes | [common-shapes.ttl](core/2.0.0/shapes/common-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/shapes/common-shapes` | 2.0.0 |
| SHACL shapes | [core-shapes.ttl](core/2.0.0/shapes/core-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/shapes/core-shapes` | 2.0.0 |
| Vocabulary | [common-error-code.ttl](core/2.0.0/vocabs/common-error-code.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/vocabs/common-error-code` | 2.0.0 |
| Vocabulary | [common-vocabulary.ttl](core/2.0.0/vocabs/common-vocabulary.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/vocabs/common-vocabulary` | 2.0.0 |
| Vocabulary | [core-error-code.ttl](core/2.0.0/vocabs/core-error-code.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/vocabs/core-error-code` | 2.0.0 |
| Vocabulary | [core-vocabulary.ttl](core/2.0.0/vocabs/core-vocabulary.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/vocabs/core-vocabulary` | 2.0.0 |
| Vocabulary | [critical-raw-material.ttl](core/2.0.0/vocabs/critical-raw-material.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/vocabs/critical-raw-material` | 2.0.0 |
| Vocabulary | [granularity-level.ttl](core/2.0.0/vocabs/granularity-level.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/vocabs/granularity-level` | 2.0.0 |
| Vocabulary | [information-type.ttl](core/2.0.0/vocabs/information-type.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/vocabs/information-type` | 2.0.0 |
| Vocabulary | [instance-status.ttl](core/2.0.0/vocabs/instance-status.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/vocabs/instance-status` | 2.0.0 |
| Vocabulary | [measurement-unit.ttl](core/2.0.0/vocabs/measurement-unit.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/vocabs/measurement-unit` | 2.0.0 |
| Vocabulary | [observed-characteristic.ttl](core/2.0.0/vocabs/observed-characteristic.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/vocabs/observed-characteristic` | 2.0.0 |
| Vocabulary | [voluntary-data-vocabulary.ttl](core/2.0.0/vocabs/voluntary-data-vocabulary.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/core/2.0.0/vocabs/voluntary-data` | 2.0.0 |

### Batteries

Content specification: `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0`  
Folder in this repository: [products/batteries/2.0.0/](products/batteries/2.0.0)

| Type | File | Identifier | Version |
|---|---|---|---|
| JSON-LD context | [batteries-context.jsonld](products/batteries/2.0.0/contexts/batteries-context.jsonld) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/contexts/batteries-context.jsonld` | 2.0.0 |
| JSON Schema | [pub-batteries.schema.json](products/batteries/2.0.0/schemas/pub-batteries.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/schemas/pub-batteries.schema.json` | 2.0.0 |
| JSON Schema | [res1-batteries.schema.json](products/batteries/2.0.0/schemas/res1-batteries.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/schemas/res1-batteries.schema.json` | 2.0.0 |
| JSON Schema | [res2-batteries.schema.json](products/batteries/2.0.0/schemas/res2-batteries.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/schemas/res2-batteries.schema.json` | 2.0.0 |
| JSON Schema | [res3-batteries.schema.json](products/batteries/2.0.0/schemas/res3-batteries.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/schemas/res3-batteries.schema.json` | 2.0.0 |
| SHACL shapes | [pub-batteries-shapes.ttl](products/batteries/2.0.0/shapes/pub-batteries-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/shapes/pub-batteries-shapes` | 2.0.0 |
| SHACL shapes | [res1-batteries-shapes.ttl](products/batteries/2.0.0/shapes/res1-batteries-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/shapes/res1-batteries-shapes` | 2.0.0 |
| SHACL shapes | [res2-batteries-shapes.ttl](products/batteries/2.0.0/shapes/res2-batteries-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/shapes/res2-batteries-shapes` | 2.0.0 |
| SHACL shapes | [res3-batteries-shapes.ttl](products/batteries/2.0.0/shapes/res3-batteries-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/shapes/res3-batteries-shapes` | 2.0.0 |
| Vocabulary | [battery-category.ttl](products/batteries/2.0.0/vocabs/battery-category.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/vocabs/battery-category` | 2.0.0 |
| Vocabulary | [battery-chemical-symbol.ttl](products/batteries/2.0.0/vocabs/battery-chemical-symbol.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/vocabs/battery-chemical-symbol` | 2.0.0 |
| Vocabulary | [battery-chemistry.ttl](products/batteries/2.0.0/vocabs/battery-chemistry.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/vocabs/battery-chemistry` | 2.0.0 |
| Vocabulary | [battery-error-code.ttl](products/batteries/2.0.0/vocabs/battery-error-code.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/vocabs/battery-error-code` | 2.0.0 |
| Vocabulary | [battery-information-type.ttl](products/batteries/2.0.0/vocabs/battery-information-type.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/vocabs/battery-information-type` | 2.0.0 |
| Vocabulary | [battery-status.ttl](products/batteries/2.0.0/vocabs/battery-status.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/vocabs/battery-status` | 2.0.0 |
| Vocabulary | [battery-vocabulary.ttl](products/batteries/2.0.0/vocabs/battery-vocabulary.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/2.0.0/vocabs/battery-vocabulary` | 2.0.0 |

### Batteries, EVB subgroup

Content specification: `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/evb/2.0.0`  
Folder in this repository: [products/batteries/subgroups/evb/2.0.0/](products/batteries/subgroups/evb/2.0.0)

| Type | File | Identifier | Version |
|---|---|---|---|
| JSON-LD context | [evb-context.jsonld](products/batteries/subgroups/evb/2.0.0/contexts/evb-context.jsonld) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/evb/2.0.0/contexts/evb-context.jsonld` | 2.0.0 |
| JSON Schema | [pub-evb.schema.json](products/batteries/subgroups/evb/2.0.0/schemas/pub-evb.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/evb/2.0.0/schemas/pub-evb.schema.json` | 2.0.0 |
| JSON Schema | [res1-evb.schema.json](products/batteries/subgroups/evb/2.0.0/schemas/res1-evb.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/evb/2.0.0/schemas/res1-evb.schema.json` | 2.0.0 |
| JSON Schema | [res2-evb.schema.json](products/batteries/subgroups/evb/2.0.0/schemas/res2-evb.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/evb/2.0.0/schemas/res2-evb.schema.json` | 2.0.0 |
| JSON Schema | [res3-evb.schema.json](products/batteries/subgroups/evb/2.0.0/schemas/res3-evb.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/evb/2.0.0/schemas/res3-evb.schema.json` | 2.0.0 |
| SHACL shapes | [pub-evb-shapes.ttl](products/batteries/subgroups/evb/2.0.0/shapes/pub-evb-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/evb/2.0.0/shapes/pub-evb-shapes` | 2.0.0 |
| SHACL shapes | [res1-evb-shapes.ttl](products/batteries/subgroups/evb/2.0.0/shapes/res1-evb-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/evb/2.0.0/shapes/res1-evb-shapes` | 2.0.0 |
| SHACL shapes | [res2-evb-shapes.ttl](products/batteries/subgroups/evb/2.0.0/shapes/res2-evb-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/evb/2.0.0/shapes/res2-evb-shapes` | 2.0.0 |
| SHACL shapes | [res3-evb-shapes.ttl](products/batteries/subgroups/evb/2.0.0/shapes/res3-evb-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/evb/2.0.0/shapes/res3-evb-shapes` | 2.0.0 |

### Batteries, IND subgroup

Content specification: `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/ind/2.0.0`  
Folder in this repository: [products/batteries/subgroups/ind/2.0.0/](products/batteries/subgroups/ind/2.0.0)

| Type | File | Identifier | Version |
|---|---|---|---|
| JSON-LD context | [ind-context.jsonld](products/batteries/subgroups/ind/2.0.0/contexts/ind-context.jsonld) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/ind/2.0.0/contexts/ind-context.jsonld` | 2.0.0 |
| JSON Schema | [pub-ind.schema.json](products/batteries/subgroups/ind/2.0.0/schemas/pub-ind.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/ind/2.0.0/schemas/pub-ind.schema.json` | 2.0.0 |
| JSON Schema | [res1-ind.schema.json](products/batteries/subgroups/ind/2.0.0/schemas/res1-ind.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/ind/2.0.0/schemas/res1-ind.schema.json` | 2.0.0 |
| JSON Schema | [res2-ind.schema.json](products/batteries/subgroups/ind/2.0.0/schemas/res2-ind.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/ind/2.0.0/schemas/res2-ind.schema.json` | 2.0.0 |
| JSON Schema | [res3-ind.schema.json](products/batteries/subgroups/ind/2.0.0/schemas/res3-ind.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/ind/2.0.0/schemas/res3-ind.schema.json` | 2.0.0 |
| SHACL shapes | [pub-ind-shapes.ttl](products/batteries/subgroups/ind/2.0.0/shapes/pub-ind-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/ind/2.0.0/shapes/pub-ind-shapes` | 2.0.0 |
| SHACL shapes | [res1-ind-shapes.ttl](products/batteries/subgroups/ind/2.0.0/shapes/res1-ind-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/ind/2.0.0/shapes/res1-ind-shapes` | 2.0.0 |
| SHACL shapes | [res2-ind-shapes.ttl](products/batteries/subgroups/ind/2.0.0/shapes/res2-ind-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/ind/2.0.0/shapes/res2-ind-shapes` | 2.0.0 |
| SHACL shapes | [res3-ind-shapes.ttl](products/batteries/subgroups/ind/2.0.0/shapes/res3-ind-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/ind/2.0.0/shapes/res3-ind-shapes` | 2.0.0 |

### Batteries, LMT subgroup

Content specification: `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/lmt/2.0.0`  
Folder in this repository: [products/batteries/subgroups/lmt/2.0.0/](products/batteries/subgroups/lmt/2.0.0)

| Type | File | Identifier | Version |
|---|---|---|---|
| JSON-LD context | [lmt-context.jsonld](products/batteries/subgroups/lmt/2.0.0/contexts/lmt-context.jsonld) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/lmt/2.0.0/contexts/lmt-context.jsonld` | 2.0.0 |
| JSON Schema | [pub-lmt.schema.json](products/batteries/subgroups/lmt/2.0.0/schemas/pub-lmt.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/lmt/2.0.0/schemas/pub-lmt.schema.json` | 2.0.0 |
| JSON Schema | [res1-lmt.schema.json](products/batteries/subgroups/lmt/2.0.0/schemas/res1-lmt.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/lmt/2.0.0/schemas/res1-lmt.schema.json` | 2.0.0 |
| JSON Schema | [res2-lmt.schema.json](products/batteries/subgroups/lmt/2.0.0/schemas/res2-lmt.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/lmt/2.0.0/schemas/res2-lmt.schema.json` | 2.0.0 |
| JSON Schema | [res3-lmt.schema.json](products/batteries/subgroups/lmt/2.0.0/schemas/res3-lmt.schema.json) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/lmt/2.0.0/schemas/res3-lmt.schema.json` | 2.0.0 |
| SHACL shapes | [pub-lmt-shapes.ttl](products/batteries/subgroups/lmt/2.0.0/shapes/pub-lmt-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/lmt/2.0.0/shapes/pub-lmt-shapes` | 2.0.0 |
| SHACL shapes | [res1-lmt-shapes.ttl](products/batteries/subgroups/lmt/2.0.0/shapes/res1-lmt-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/lmt/2.0.0/shapes/res1-lmt-shapes` | 2.0.0 |
| SHACL shapes | [res2-lmt-shapes.ttl](products/batteries/subgroups/lmt/2.0.0/shapes/res2-lmt-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/lmt/2.0.0/shapes/res2-lmt-shapes` | 2.0.0 |
| SHACL shapes | [res3-lmt-shapes.ttl](products/batteries/subgroups/lmt/2.0.0/shapes/res3-lmt-shapes.ttl) | `https://repository.product-passport.ec.europa.eu/semantics/products/batteries/subgroups/lmt/2.0.0/shapes/res3-lmt-shapes` | 2.0.0 |

