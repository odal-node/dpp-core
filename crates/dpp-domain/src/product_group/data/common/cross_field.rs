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

/// The refusal for a link that `field` holds and that is no web address: `http` or `https`, a host
/// and printable ASCII, as a manufacturer's website is checked. The schemas take any text there,
/// and a page that offers a `javascript:` text as a link has its reader run it. A
/// blank text states nothing.
pub(in crate::product_group) fn link_error(field: &str, link: Option<&str>) -> Option<FieldError> {
    let link = link.filter(|link| !link.trim().is_empty() && !is_absolute_web_locator(link))?;
    Some(FieldError {
        field: format!("/{field}"),
        message: format!("{link:?} must be an absolute http or https URL in printable ASCII"),
    })
}

/// [`link_error`] for a field whose schema takes a link or a text. A text stays as it is, unless
/// a browser would read it as an address.
pub(in crate::product_group) fn link_or_text_error(
    field: &str,
    value: Option<&str>,
) -> Option<FieldError> {
    link_error(field, value.filter(|text| reads_as_an_address(text)))
}

/// Whether `text` begins with a scheme, a colon and something right after it. In
/// `Step 1: remove the lid` and in `Lid: four screws` the colon ends words.
///
/// The scheme is read as a browser reads it: without the spaces and control characters before it,
/// and without the tabs and line breaks in it. A script also runs with white space after the colon,
/// and it runs in the page that offers it. What any other scheme opens, an `https` link can open
/// as well, so with white space after its colon it stays a text, as `Repairs:` above a list is.
fn reads_as_an_address(text: &str) -> bool {
    let mut rest = text.trim_start_matches(|c: char| c <= ' ').chars();
    let mut scheme = String::new();
    loop {
        match rest.next() {
            Some(':') => break,
            Some('\t' | '\n' | '\r') => {}
            Some(c) if c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.') => scheme.push(c),
            _ => return false,
        }
    }
    scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && (scheme.eq_ignore_ascii_case("javascript")
            || rest.next().is_some_and(|c| !c.is_whitespace()))
}
