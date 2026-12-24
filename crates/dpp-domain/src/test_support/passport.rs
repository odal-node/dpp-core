//! A passport, and the parts of one that belong to no product group.

use chrono::Utc;

use crate::passport::{ManufacturerInfo, Passport, PassportId};
use crate::product_group::ProductGroup;
use crate::status::PassportStatus;

/// A minimal, valid `Passport` with no product group data.
pub(crate) fn sample_passport() -> Passport {
    let now = Utc::now();
    Passport {
        id: PassportId::new(),
        batch_id: None,
        serial_number: None,
        product_name: "Test Product".into(),
        product_group: ProductGroup::Textile,
        applicable_instruments: vec![crate::instrument::InstrumentRef::from_catalog("espr")],
        content_specifications: Vec::new(),
        granularity: Some(crate::catalog::Granularity::Item),
        manufacturer: ManufacturerInfo {
            name: "Test Manufacturer".into(),
            address: "Berlin, DE".into(),
            country: None,
            did_web_url: None,
            registered_trade_mark: None,
            identifier: None,
            registered_trade_name: None,
            electronic_address: None,
            website: None,
            email: None,
            telephone: None,
        },
        materials: vec![],
        co2e_per_unit: None,
        repairability_score: None,
        compliance_result: None,
        lint_result: None,
        product_group_data: None,
        status: PassportStatus::Draft,
        qr_code_url: None,
        carrier_serial: None,
        jws_signature: None,
        public_jws_signature: None,
        disclosure_signatures: Default::default(),
        personal_data: Default::default(),
        created_at: now,
        updated_at: now,
        published_at: None,
        placed_on_market_date: None,
        schema_version: "1.0.0".into(),
        retention_locked: false,
        version: 1,
        supersedes_id: None,
        derived_from: Vec::new(),
        component_refs: Vec::new(),
        life_status: None,
        retention_until: None,
        product_id: None,
        commodity_code: None,
        operator_identifier: None,
        responsible_operator: None,
        facility: None,
        seal: None,
        left_out: Default::default(),
    }
}

/// The schema version the catalog marks current for `product_group`, which a draft carrying
/// that product group's data declares when it is to be published: first publish holds the
/// data to the declared version.
pub(crate) fn current_schema_version(product_group: &str) -> String {
    crate::catalog::ProductGroupCatalog::new()
        .current_schema_version(product_group)
        .expect("the catalog knows the product group")
        .to_owned()
}

/// A valid document reference to `https://example.invalid/docs/<name>.pdf`.
pub(crate) fn sample_document(name: &str) -> crate::document::DocumentReference {
    crate::document::DocumentReference::new(
        format!("https://example.invalid/docs/{name}.pdf"),
        "application/pdf",
        Some(format!("Document {name}")),
        Some("sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=".to_owned()),
    )
    .and_then(|document| document.with_language("en-IE"))
    .expect("a valid document reference")
}

/// A list holding one valid document reference, as [`sample_document`] builds it.
pub(crate) fn sample_documents(name: &str) -> crate::document::DocumentList {
    crate::document::DocumentList::new(vec![sample_document(name)]).expect("one valid reference")
}

/// A text stated in one language, `en-IE`.
pub(crate) fn sample_text(text: &str) -> crate::localized_text::LocalizedText {
    crate::localized_text::LocalizedText::new([("en-IE", text)]).expect("a text in one language")
}

/// A `Passport` with **every** optional field populated, so serialising it
/// yields every key the type is capable of emitting.
///
/// `sample_passport` is minimal on purpose, and most fields here are
/// `skip_serializing_if` — a minimal instance simply omits them, so a test
/// asserting something about the wire shape would silently be asserting it
/// about a subset. Anything reasoning over `Passport`'s JSON keys must build
/// from this.
pub(crate) fn fully_populated_passport() -> Passport {
    use crate::compliance::ComplianceResult;
    use crate::identifier::CommodityCode;
    use crate::passport::{
        ComponentRef, DerivationRef, FacilitySnapshot, LifeStatus, PassportRef, Quantity,
        SecondLifeOperation,
    };
    use crate::plausibility::LintResult;
    use crate::product_group::{CarbonFootprint, RepairabilityScore};
    use crate::seal::{SealConformanceLevel, SealFormat, SealedEnvelope};

    let now = Utc::now();
    let reference = PassportRef {
        uri: "https://id.example/dpp/1".to_owned(),
        public_jws_hash: "0".repeat(64),
    };

    let mut passport = sample_passport();
    passport.batch_id = Some("LOT-2026-001".to_owned());
    passport.co2e_per_unit = Some(CarbonFootprint::from_kg(45.2));
    passport.repairability_score = Some(RepairabilityScore::from_scalar(7.5));
    passport.compliance_result = Some(ComplianceResult {
        input_hash: Some("0".repeat(64)),
        ..ComplianceResult::default()
    });
    passport.lint_result = Some(LintResult {
        pack_version: "1.0.0".to_owned(),
        findings: Vec::new(),
        assessed_at: now,
    });
    passport.qr_code_url = Some("https://id.example/01/09506000134352/21/A".to_owned());
    passport.carrier_serial = Some("A".to_owned());
    passport.jws_signature = Some("eyJ..a".to_owned());
    passport.public_jws_signature = Some("eyJ..b".to_owned());
    passport
        .disclosure_signatures
        .insert("public+restricted".to_owned(), "eyJ..c".to_owned());
    passport.personal_data.insert(
        "repairHistoryUrl".to_owned(),
        crate::personal_data::PersonalDataStatement::NothingHeld,
    );
    passport.published_at = Some(now);
    passport.placed_on_market_date = Some(now.date_naive());
    passport.supersedes_id = Some(PassportId::new());
    // All three are `skip_serializing_if`, so leaving any of them `None` would
    // stop the passport emitting that key at all — and anything reasoning over
    // this instance's JSON would then pass while never having seen the field.
    passport.serial_number = Some("SN-2026-00042".to_owned());
    passport.content_specifications = vec![
        "https://specifications.example/core/1.0.0".to_owned(),
        "https://specifications.example/product/batteries/1.0.0".to_owned(),
    ];
    passport.manufacturer.registered_trade_name = Some("Example Batteries".to_owned());
    passport.manufacturer.registered_trade_mark = Some("EXAMPLE BATTERIES".to_owned());
    passport.manufacturer.identifier = Some(
        crate::identifier::ActorIdentifier::iso6523(
            crate::identifier::Icd::lei(),
            "529900T8BM49AURSDO55",
        )
        .expect("an LEI"),
    );
    passport.manufacturer.electronic_address = Some("contact@batteries.example".to_owned());
    passport.manufacturer.website = Some("https://batteries.example".to_owned());
    passport.manufacturer.email = Some("info@batteries.example".to_owned());
    passport.manufacturer.telephone = Some("+49 30 1234567".to_owned());
    passport.derived_from = vec![DerivationRef {
        reference: reference.clone(),
        operation: SecondLifeOperation::Repurposing,
    }];
    passport.component_refs = vec![ComponentRef {
        reference,
        quantity: Some(Quantity {
            value: 2.0,
            unit: None,
        }),
        role: Some("cell".to_owned()),
    }];
    // Agrees with the `Repurposing` edge above on purpose: the consistency rule
    // in `dpp-rules` reports a status its derivation edges do not support, and a
    // fixture that tripped its own rule would be a poor example of a passport.
    passport.life_status = Some(LifeStatus::Repurposed);
    passport.retention_until = Some(now);
    passport.product_id = Some(uuid::Uuid::nil());
    passport.commodity_code = Some(CommodityCode::parse("85076000").expect("valid CN-8").into());
    passport.operator_identifier = Some("DE123456789".to_owned());
    passport.responsible_operator = Some(crate::operator::ResponsibleOperatorSnapshot {
        operator: crate::operator::ResponsibleOperator {
            did: "did:web:acme.example.com".to_owned(),
            name: "Acme GmbH".to_owned(),
            role: crate::operator::OperatorRole::AuthorisedRepresentative,
            eu_operator_id: Some("DE123456789".to_owned()),
            eu_operator_id_scheme: Some("vat".to_owned()),
            identifier: None,
            country: "DE".to_owned(),
            registered_trade_name: Some("Acme".to_owned()),
            postal_address: Some("Alexanderplatz 1, 10178 Berlin".to_owned()),
            electronic_address: Some("compliance@acme.example.com".to_owned()),
        },
        basis: crate::operator::ResponsibilityBasis::MarketSurveillanceArt4,
    });
    passport.facility = Some(FacilitySnapshot {
        scheme: "gln".to_owned(),
        value: "4012345000009".to_owned(),
        name: "Werk Nord".to_owned(),
        country: "DE".to_owned(),
        address: Some("Werkstrasse 4, 21079 Hamburg, DE".to_owned()),
        locality: Some("Hamburg".to_owned()),
        region: Some("Hamburg".to_owned()),
        identifier: None,
    });
    passport.seal = Some(SealedEnvelope {
        format: SealFormat::Cades,
        seal_value: "MIIB".to_owned(),
        signing_cert_ref: Some("urn:cert:1".to_owned()),
        conformance_level: Some(SealConformanceLevel::BaselineLt),
        sealed_at: now,
        placeholder: false,
    });
    passport
}
