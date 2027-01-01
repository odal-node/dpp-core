//! The `battery` case, which `all_product_group_cases` leaves out.

use dpp_domain::{ProductGroup, ProductGroupData};

use super::shared::VALID_GTIN;

/// Battery, built from its wire form.
///
/// It is absent from `all_product_group_cases` (its mapping is exercised by the
/// end-to-end battery test), but it is the reference product group and carries
/// more non-public fields than any other, so a committed Environment that
/// omitted it would omit the one worth reading. Restricted and individual-tier
/// fields are present deliberately: their absence from the committed output is
/// what a reviewer should be checking.
pub(crate) fn battery_case() -> (ProductGroup, ProductGroupData, &'static str) {
    let data = serde_json::from_value(serde_json::json!({
        "productGroup": "battery",
        "productIdentifier": { "scheme": "gs1", "gtin": VALID_GTIN },
        "batteryChemistry": ["lithiumIonLFP"],
        "nominalVoltageV": 3.7,
        "nominalCapacityAh": 50.0,
        "expectedLifetimeCycles": 1000,
        "co2ePerUnitKg": 85.0,
        "anodeMaterial": [{ "name": "graphite", "weightPct": 45.0 }],
        "cathodeMaterial": [{ "name": "lithium-iron-phosphate", "weightPct": 30.0 }],
        "electrolyteMaterial": [{ "name": "LiPF6", "weightPct": 12.0 }],
        "dueDiligenceUrl": "https://acme.example.com/due-diligence",
        "dismantlingInformationDocument": [{
            "url": "https://acme.example.com/dismantling.pdf",
            "mediaType": "application/pdf",
            "integrity": "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU="
        }],
        "sohMethodology": "IEC 62660-1 capacity fade",
        "stateOfHealth": { "parameterSet": "electricVehicle", "socePct": 97.5 },
        // Texts stated by language, so the committed Environment holds a MultiLanguageProperty
        // and the external AAS implementations load one.
        "extinguishingAgent": {
            "en-IE": "Water mist or ABC dry powder",
            "ga-IE": "Ceo uisce nó púdar tirim ABC"
        },
        "cycleLifeReferenceTest": { "en-IE": "IEC 62660-1, 1 C charge at 25 C" },
        "batteryType": "ev"
    }))
    .expect("the battery wire form is valid");
    (ProductGroup::Battery, data, "1.0.0")
}
