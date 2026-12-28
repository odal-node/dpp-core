//! Rules between fields that more than one product group's data has.

use dpp_rules::common::identifier::is_absolute_web_locator;

use crate::field_error::FieldError;

use super::SvhcSubstance;

/// Validate a list of SVHC substance declarations. Delegates to [`dpp_rules`].
pub fn validate_svhc_substances(substances: &[SvhcSubstance]) -> Result<(), String> {
    let inputs: Vec<dpp_rules::SvhcInput<'_>> = substances
        .iter()
        .map(|s| dpp_rules::SvhcInput {
            cas_number: &s.cas_number,
            substance_name: &s.substance_name,
            concentration_pct: s.concentration_pct,
        })
        .collect();
    dpp_rules::validate_svhc_substances(&inputs)
}

/// The refusal for a declaration under `svhcSubstances` that cannot be right.
pub(in crate::product_group) fn svhc_error(
    substances: Option<&[SvhcSubstance]>,
) -> Option<FieldError> {
    let message = validate_svhc_substances(substances?).err()?;
    Some(FieldError {
        field: "/svhcSubstances".to_owned(),
        message,
    })
}

/// The refusal for a country `field` holds that does not exist. A schema can ask for two
/// capital letters, and `ZZ` is two capital letters.
pub(in crate::product_group) fn country_error(field: &str, code: &str) -> Option<FieldError> {
    (!dpp_rules::country_code_valid(code)).then(|| FieldError {
        field: format!("/{field}"),
        message: format!("'{code}' is not an ISO 3166-1 alpha-2 country code"),
    })
}

/// The refusal for a link that `field` holds and that is no web address. The schemas take any
/// text there, and a page that offers a `javascript:` text as a link has its reader run it. A
/// blank text states nothing.
pub(in crate::product_group) fn link_error(field: &str, link: Option<&str>) -> Option<FieldError> {
    let link = link.filter(|link| !link.trim().is_empty() && !is_absolute_web_locator(link))?;
    Some(FieldError {
        field: format!("/{field}"),
        message: format!("{link:?} must be an absolute http or https URL in printable ASCII"),
    })
}
