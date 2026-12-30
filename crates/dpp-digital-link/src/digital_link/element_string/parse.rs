//! Parsing of a GS1 element string into its application identifiers.

use std::collections::HashMap;

use dpp_domain::Gtin;

use super::super::error::DigitalLinkError;
use super::super::link::{DigitalLink, check_qualifier_order, check_resolver_base};
use super::super::syntax_dictionary::{AiSpec, ai_len_for_prefix, ai_pairing_rules, ai_spec};
use super::super::value::read_value;

/// The FNC1 separator, as a scanner transmits it.
const FNC1: char = '\u{1D}';

/// GS1 AI data decoded from a scanned element string.
///
/// The typed fields are the AIs this crate models in a Digital Link path. Every
/// other AI is kept in [`ElementString::other`], in the order it was read —
/// data scanned off a physical product is never silently dropped.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ElementString {
    /// The symbology identifier that prefixed the data, e.g. `"]d2"`, if present.
    pub symbology: Option<String>,
    /// AI 01, normalised to 14 digits and check-digit validated.
    pub gtin: Option<Gtin>,
    /// AI 22 — consumer product variant.
    pub variant: Option<String>,
    /// AI 10 — batch/lot.
    pub batch: Option<String>,
    /// AI 21 — serial.
    pub serial: Option<String>,
    /// AI 235 — third-party controlled serial.
    pub tpcsn: Option<String>,
    /// Every AI not modelled above, as `(ai, value)`, in the order read.
    pub other: Vec<(String, String)>,
}

impl ElementString {
    /// Parse a scanned element string.
    ///
    /// Accepts an optional leading symbology identifier (`]` plus two
    /// characters). Values of pre-defined-length AIs are taken at their exact
    /// length; variable-length values run to the next FNC1 or the end of input.
    ///
    /// # Errors
    ///
    /// - [`DigitalLinkError::UnknownApplicationIdentifier`] — no AI in GS1's
    ///   dictionary matches at this position. Parsing stops rather than
    ///   guessing, because a mis-split shifts every subsequent value.
    /// - [`DigitalLinkError::TrailingUnpairedSegment`] — an AI with no value, or
    ///   a pre-defined-length AI with fewer characters left than its length.
    /// - A value its AI does not allow. Each value is held to the rule
    ///   [`DigitalLink::parse`] applies to the same AI in a URI, and refused with
    ///   the same error: [`DigitalLinkError::ValueTooLong`] or
    ///   [`DigitalLinkError::ValueTooShort`] for its length,
    ///   [`DigitalLinkError::OutsideCset82`] or [`DigitalLinkError::OutsideCharset`]
    ///   for a character outside its set, [`DigitalLinkError::DotSegmentValue`] for
    ///   `.` or `..`, and [`DigitalLinkError::InvalidCheckDigit`],
    ///   [`DigitalLinkError::InvalidCheckPair`], [`DigitalLinkError::NonZeroFiller`]
    ///   or [`DigitalLinkError::InvalidCompanyPrefix`] for the linters its entry
    ///   names.
    /// - GTIN errors, when AI 01 is present and malformed.
    /// - [`DigitalLinkError::ConflictingValues`] when an AI is repeated with
    ///   another value, which GS1's syntax engine refuses too. The same value
    ///   again is read once.
    /// - [`DigitalLinkError::MissingRequiredApplicationIdentifier`] when a
    ///   `req=` rule from the dictionary is not satisfied.
    /// - [`DigitalLinkError::MutuallyExclusiveApplicationIdentifiers`] when an
    ///   `ex=` rule from the dictionary is broken.
    #[allow(
        clippy::string_slice,
        reason = "the AI starts the text it is cut from, and the length of its value is one that `find` or `byte_len_of_chars` gave"
    )]
    pub fn parse(input: &str) -> Result<Self, DigitalLinkError> {
        let (symbology, mut rest) = split_symbology(input);
        let mut out = ElementString {
            symbology: symbology.map(str::to_owned),
            ..Default::default()
        };
        let mut parsed_ais = Vec::new();
        let mut values: HashMap<&str, String> = HashMap::new();

        while !rest.is_empty() {
            // A separator may precede the next AI when the previous value was
            // pre-defined length and the encoder emitted one anyway.
            rest = rest.trim_start_matches(FNC1);
            if rest.is_empty() {
                break;
            }

            let (ai, spec) = match_ai(rest)?;
            rest = &rest[ai.len()..];

            let value_len = if spec.predefined_length {
                byte_len_of_chars(rest, spec.max_len)
                    .ok_or_else(|| DigitalLinkError::TrailingUnpairedSegment(ai.to_owned()))?
            } else {
                rest.find(FNC1).unwrap_or(rest.len())
            };

            let value = &rest[..value_len];
            rest = &rest[value_len..];

            if value.is_empty() {
                return Err(DigitalLinkError::TrailingUnpairedSegment(ai.to_owned()));
            }
            let value = read_value(ai, spec, value)?;

            if let Some(first) = values.get(spec.ai.as_str()) {
                if *first == value {
                    continue;
                }
                return Err(DigitalLinkError::ConflictingValues {
                    ai: spec.ai.clone(),
                    first: first.clone(),
                    second: value,
                });
            }
            out.assign(ai, &value)?;
            parsed_ais.push(spec);
            values.insert(&spec.ai, value);
        }

        validate_pairings(&parsed_ais)?;
        Ok(out)
    }

    /// Route one decoded AI to its typed field, or to `other`. `value` is what
    /// [`read_value`] returned for it, so AI 01 is already 14 digits.
    fn assign(&mut self, ai: &str, value: &str) -> Result<(), DigitalLinkError> {
        match ai {
            "01" => self.gtin = Some(Gtin::parse(value)?),
            "22" => self.variant = Some(value.to_owned()),
            "10" => self.batch = Some(value.to_owned()),
            "21" => self.serial = Some(value.to_owned()),
            "235" => self.tpcsn = Some(value.to_owned()),
            _ => self.other.push((ai.to_owned(), value.to_owned())),
        }
        Ok(())
    }

    /// Build a Digital Link URI on `resolver_base` from the decoded AIs.
    ///
    /// # Errors
    ///
    /// [`DigitalLinkError::MissingGtin`] when no AI 01 was present.
    ///
    /// [`DigitalLinkError::MixedQualifierSequences`] when AI 235 is present with
    /// AI 22, 10 or 21: GS1 defines no link using both, so the link is refused
    /// here, as [`DigitalLink::parse`] would refuse the URI it prints.
    ///
    /// [`DigitalLinkError::InvalidScheme`], [`DigitalLinkError::InvalidHost`] or
    /// [`DigitalLinkError::InvalidPathSegment`] when `resolver_base` is not the
    /// start of such a URI.
    ///
    /// GS1 defines sixteen Digital Link primary keys and [`DigitalLink`] now
    /// reads all of them, but this type models the GTIN family of AIs as typed
    /// fields, so an element string keyed on another primary key keeps that key
    /// in [`ElementString::other`] and cannot be lifted to a link from here.
    /// Parsing a *URI* on any primary key is unaffected.
    pub fn to_digital_link(&self, resolver_base: &str) -> Result<DigitalLink, DigitalLinkError> {
        let gtin = self.gtin.clone().ok_or(DigitalLinkError::MissingGtin)?;

        // Emitted in GS1's canonical qualifier order for AI 01, which is the
        // order `dlpkey=22,10,21|235` declares.
        let mut qualifiers = Vec::new();
        for (ai, value) in [
            ("22", &self.variant),
            ("10", &self.batch),
            ("21", &self.serial),
            ("235", &self.tpcsn),
        ] {
            if let Some(v) = value {
                qualifiers.push((ai.to_owned(), v.clone()));
            }
        }

        let link = DigitalLink {
            resolver_base: check_resolver_base(resolver_base)?.to_owned(),
            primary_key: super::super::primary_key::PrimaryKey::Gtin(gtin),
            qualifiers,
        };
        // Refused here rather than printed: a link `DigitalLink::parse` would reject.
        check_qualifier_order(link.primary_key.ai(), &link.qualifiers)?;
        Ok(link)
    }
}

fn validate_pairings(ais: &[&'static AiSpec]) -> Result<(), DigitalLinkError> {
    for spec in ais {
        let rules = ai_pairing_rules(&spec.ai);
        for alternatives in &rules.requirements {
            let satisfied = alternatives.iter().any(|group| {
                group.iter().all(|required| {
                    ais.iter()
                        .any(|candidate| ai_pattern_matches(required, &candidate.ai))
                })
            });
            if !satisfied {
                let required = alternatives
                    .iter()
                    .map(|group| group.join("+"))
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(DigitalLinkError::MissingRequiredApplicationIdentifier {
                    ai: spec.ai.clone(),
                    required,
                });
            }
        }

        for pattern in &rules.exclusions {
            if let Some(excluded) = ais.iter().find(|candidate| {
                candidate.ai != spec.ai && ai_pattern_matches(pattern, &candidate.ai)
            }) {
                return Err(DigitalLinkError::MutuallyExclusiveApplicationIdentifiers {
                    ai: spec.ai.clone(),
                    excluded: excluded.ai.clone(),
                });
            }
        }
    }

    Ok(())
}

fn ai_pattern_matches(pattern: &str, ai: &str) -> bool {
    pattern.len() == ai.len()
        && pattern.bytes().zip(ai.bytes()).all(|(expected, actual)| {
            expected == actual || (expected == b'n' && actual.is_ascii_digit())
        })
}

/// The byte length of the first `chars` characters of `text`, or `None` when
/// `text` holds fewer. A pre-defined length counts characters, as GS1 does, so a
/// value holding a multi-byte character is cut after that character, never in it.
fn byte_len_of_chars(text: &str, chars: usize) -> Option<usize> {
    text.char_indices()
        .map(|(at, _)| at)
        .chain(std::iter::once(text.len()))
        .nth(chars)
}

/// Split a leading symbology identifier (`]` plus two characters) from the data.
fn split_symbology(input: &str) -> (Option<&str>, &str) {
    match input.split_at_checked(3) {
        Some((symbology, data)) if symbology.starts_with(']') => (Some(symbology), data),
        _ => (None, input),
    }
}

/// Read the AI at the start of `rest`, using GS1's rule that the leading two
/// digits determine the AI's length.
///
/// Deterministic by construction, which longest-match is not: an AI followed by
/// a value whose first digits happen to complete a longer AI would be
/// mis-split, and every value after it would shift.
fn match_ai(
    rest: &str,
) -> Result<(&str, &'static super::super::syntax_dictionary::AiSpec), DigitalLinkError> {
    // Report a bounded prefix on failure: the remainder of the buffer is not an
    // identifier, and echoing all of it into an error message is noise.
    let unknown =
        || DigitalLinkError::UnknownApplicationIdentifier(rest.chars().take(4).collect::<String>());

    let prefix = rest.get(..2).ok_or_else(unknown)?;
    let len = ai_len_for_prefix(prefix).ok_or_else(unknown)?;
    let ai = rest.get(..len).ok_or_else(unknown)?;
    let spec = ai_spec(ai).ok_or_else(unknown)?;
    Ok((ai, spec))
}
