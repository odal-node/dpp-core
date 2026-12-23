//! What an error says to whoever reads it.

use super::super::*;

/// This text is what a host passes on, so it is written for the person who has to
/// correct the document, not for the one who wrote the type.
#[test]
fn a_validation_error_reads_as_a_sentence_per_field() {
    let error = |field: &str, code: &str, message: &str| PluginFieldError {
        field: field.into(),
        code: code.into(),
        message: message.into(),
    };
    let refused = PluginError::ValidationErrors(vec![
        error("/batteryType", "missing", "batteryType is required"),
        error(
            "/nominalVoltageV",
            "type",
            "nominalVoltageV must be a finite number",
        ),
    ]);
    assert_eq!(
        refused.to_string(),
        "validation errors: /batteryType: batteryType is required (missing); \
         /nominalVoltageV: nominalVoltageV must be a finite number (type)"
    );
}
