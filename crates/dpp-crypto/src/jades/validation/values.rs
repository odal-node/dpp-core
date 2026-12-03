//! DER-encoded certificate and revocation material for JAdES validation.

use base64::Engine;
use serde_json::{Map, Value, json};

use super::JadesValidationError;

/// DER-encoded certificate and revocation values used by JAdES validation.
///
/// The caller selects values according to the applicable validation policy.
/// This type only encodes X.509 certificates, CRLs, and OCSP responses into
/// the ETSI JSON representation; it does not parse, fetch, or validate them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JadesValidationValues {
    /// DER-encoded X.509 certificates for `xVals` or `validationVals.xVals`.
    pub certificates: Vec<Vec<u8>>,
    /// DER-encoded X.509 CRLs for `rVals.crlVals`.
    pub crls: Vec<Vec<u8>>,
    /// DER-encoded OCSP responses specified by RFC 6960, as updated by RFC 9654,
    /// for `rVals.ocspVals`. This type carries the values without parsing or
    /// validating the response or its nonce.
    pub ocsp_responses: Vec<Vec<u8>>,
}

impl JadesValidationValues {
    fn validate(&self) -> Result<(), JadesValidationError> {
        if self
            .certificates
            .iter()
            .chain(&self.crls)
            .chain(&self.ocsp_responses)
            .any(Vec::is_empty)
        {
            return Err(JadesValidationError::EmptyValue);
        }
        Ok(())
    }

    pub(crate) fn certificate_values(&self) -> Result<Option<Value>, JadesValidationError> {
        self.validate()?;
        if self.certificates.is_empty() {
            return Ok(None);
        }

        Ok(Some(Value::Array(
            self.certificates
                .iter()
                .map(|certificate| {
                    json!({
                        "x509Cert": {
                            "val": base64::engine::general_purpose::STANDARD.encode(certificate)
                        }
                    })
                })
                .collect(),
        )))
    }

    pub(crate) fn revocation_values(&self) -> Result<Option<Value>, JadesValidationError> {
        self.validate()?;
        let mut values = Map::new();
        if !self.crls.is_empty() {
            values.insert("crlVals".to_owned(), pki_values(&self.crls));
        }
        if !self.ocsp_responses.is_empty() {
            values.insert("ocspVals".to_owned(), pki_values(&self.ocsp_responses));
        }
        Ok((!values.is_empty()).then_some(Value::Object(values)))
    }

    pub(crate) fn validation_values(&self) -> Result<Option<Value>, JadesValidationError> {
        let certificates = self.certificate_values()?;
        let revocation = self.revocation_values()?;
        if certificates.is_none() && revocation.is_none() {
            return Ok(None);
        }

        let mut values = Map::new();
        if let Some(certificates) = certificates {
            values.insert("xVals".to_owned(), certificates);
        }
        if let Some(revocation) = revocation {
            values.insert("rVals".to_owned(), revocation);
        }
        Ok(Some(Value::Object(values)))
    }
}

fn pki_values(values: &[Vec<u8>]) -> Value {
    Value::Array(
        values
            .iter()
            .map(|der| {
                json!({
                    "val": base64::engine::general_purpose::STANDARD.encode(der)
                })
            })
            .collect(),
    )
}
