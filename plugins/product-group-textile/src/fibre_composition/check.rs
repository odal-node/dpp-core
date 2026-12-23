//! The check of a declared fibre composition.

use dpp_plugin_sdk::rules::{FibreInput, validate_fibre_composition};
use dpp_plugin_sdk::traits::{PluginError, PluginFieldError};
use serde_json::Value;

/// Refuse a composition that cannot be true: a share outside 0 to 100, a country that
/// does not exist, or shares that do not add up to about 100 %.
///
/// That is a mistake in the data and not a textile that breaks the law, so it is a
/// refused field and no verdict. The rule is the one the library applies to the same
/// data before it is published.
pub fn check(input: &Value) -> Result<(), PluginError> {
    let refused = |field: String, code: &str, message: String| PluginFieldError {
        field,
        code: code.to_owned(),
        message,
    };
    let fibres = input.get("fibreComposition").and_then(Value::as_array);
    let mut errors = Vec::new();
    let mut inputs = Vec::new();
    for (i, fibre) in fibres.into_iter().flatten().enumerate() {
        // Without its share the entry is incomplete. Leaving it out would judge the
        // rest as if it were the whole.
        let stated = fibre.get("pct").filter(|pct| !pct.is_null());
        match stated.and_then(Value::as_f64) {
            Some(pct) => inputs.push(FibreInput {
                fibre: fibre.get("fibre").and_then(Value::as_str).unwrap_or(""),
                pct,
                country_of_origin: fibre.get("countryOfOrigin").and_then(Value::as_str),
            }),
            None => errors.push(refused(
                format!("/fibreComposition/{i}/pct"),
                if stated.is_some() { "type" } else { "missing" },
                "each fibre must state its share as a number".to_owned(),
            )),
        }
    }
    if errors.is_empty()
        && let Err(why) = validate_fibre_composition(&inputs)
    {
        errors.push(refused("/fibreComposition".to_owned(), "invalid", why));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(PluginError::ValidationErrors(errors))
    }
}
