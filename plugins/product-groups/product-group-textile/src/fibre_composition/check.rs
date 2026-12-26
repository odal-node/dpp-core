//! The check of a declared fibre composition.

use dpp_plugin_sdk::rules::{FibreInput, validate_fibre_composition};
use dpp_plugin_sdk::validate::Validator;
use serde_json::Value;

/// Refuse a composition that cannot be true: a share outside 0 to 100, a country that
/// does not exist, or shares that do not add up to about 100 %.
///
/// That is a mistake in the data and not a textile that breaks the law, so it is a
/// refused field and no verdict. The rule is [`validate_fibre_composition`].
pub fn check(input: &Value, data: &mut Validator<'_>) {
    let Some(fibres) = input.get("fibreComposition").and_then(Value::as_array) else {
        return;
    };
    let mut inputs = Vec::new();
    for (i, fibre) in fibres.iter().enumerate() {
        let stated = |member: &str| fibre.get(member).filter(|value| !value.is_null());
        let (name, pct) = (stated("fibre"), stated("pct"));
        let country = stated("countryOfOrigin");
        let mut refuse = |member: &str, value: Option<&Value>, message: &str| {
            let code = if value.is_some() { "type" } else { "missing" };
            data.refuse(format!("/fibreComposition/{i}/{member}"), code, message);
        };
        // An entry without its name or its share is incomplete. Leaving it out would judge
        // the rest as if it were the whole.
        match name.and_then(Value::as_str) {
            None => refuse("fibre", name, "each fibre must be named"),
            Some(blank) if blank.trim().is_empty() => {
                refuse("fibre", None, "each fibre must be named");
            }
            Some(_) => {}
        }
        if pct.and_then(Value::as_f64).is_none() {
            refuse("pct", pct, "each fibre must state its share as a number");
        }
        if country.is_some_and(|code| !code.is_string()) {
            refuse("countryOfOrigin", country, "the country must be a code");
        }
        // The rule below reads the shares. What a fibre is called only names it there.
        if let Some(pct) = pct.and_then(Value::as_f64) {
            let named = name
                .and_then(Value::as_str)
                .filter(|n| !n.trim().is_empty());
            inputs.push(FibreInput {
                fibre: named.unwrap_or("unnamed"),
                pct,
                country_of_origin: country.and_then(Value::as_str),
            });
        }
    }
    if inputs.len() == fibres.len()
        && !fibres.is_empty()
        && let Err(why) = validate_fibre_composition(&inputs)
    {
        data.refuse("/fibreComposition", "invalid", why);
    }
}
