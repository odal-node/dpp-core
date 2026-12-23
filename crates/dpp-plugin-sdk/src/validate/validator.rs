//! The validator a plugin builds its checks from.

use dpp_plugin_traits::{PluginError, PluginFieldError, PluginInput};
use dpp_rules::common::identifier::{
    DidRejection, Gs1KeyRejection, WebUrlRejection, check_did, check_gs1_key, check_web_url,
};
use serde_json::Value;

/// A present, non-null value for `key`, or `None` if absent/null.
fn present<'a>(input: &'a Value, key: &str) -> Option<&'a Value> {
    match input.get(key) {
        Some(Value::Null) | None => None,
        other => other,
    }
}

/// A failure to report: its code, and what it says.
type Failure = (&'static str, String);

/// Why `name` could not be read as `what`: nothing is there, or something else is.
///
/// The two are different mistakes with different remedies, so they never share a
/// code. A sender told that a field is missing, when it is there as the wrong
/// type, looks in the wrong place.
fn unreadable(value: Option<&Value>, name: &str, what: &str) -> Failure {
    match value {
        None => ("missing", format!("{name} is required")),
        Some(_) => ("type", format!("{name} must be {what}")),
    }
}

/// What is wrong with `value` as a whole number of at least 1, if anything is.
fn not_a_positive_int(value: &Value, key: &str) -> Option<Failure> {
    if value.as_u64().is_some_and(|n| n > 0) {
        None
    } else if value.is_u64() || value.is_i64() {
        Some(("out_of_range", format!("{key} must be at least 1")))
    } else {
        Some(("type", format!("{key} must be a whole number")))
    }
}

/// Read a finite number field (ignores absent/non-numeric/NaN/inf).
#[must_use]
pub fn num(input: &PluginInput, key: &str) -> Option<f64> {
    input
        .get(key)
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite())
}

/// Read a string field.
#[must_use]
pub fn str_of<'a>(input: &'a PluginInput, key: &str) -> Option<&'a str> {
    input.get(key).and_then(Value::as_str)
}

/// Fluent per-field validator. See module docs.
pub struct Validator<'a> {
    input: &'a Value,
    errors: Vec<PluginFieldError>,
}

impl<'a> Validator<'a> {
    #[must_use]
    pub fn new(input: &'a PluginInput) -> Self {
        Self {
            input,
            errors: Vec::new(),
        }
    }

    fn push_opt(&mut self, key: &str, err: Option<(&str, String)>) {
        if let Some((code, message)) = err {
            self.errors.push(PluginFieldError {
                field: format!("/{key}"),
                code: code.to_owned(),
                message,
            });
        }
    }

    /// Record a failure against an already-built field path.
    ///
    /// [`push_opt`](Self::push_opt) derives `/{key}` from a single field name,
    /// which cannot name a field *inside* an object. A nested identifier
    /// reports `/productIdentifier/gtin`, so the caller builds the path.
    fn push_at(&mut self, field: String, code: &str, message: String) {
        self.errors.push(PluginFieldError {
            field,
            code: code.to_owned(),
            message,
        });
    }

    /// Require a present, non-empty string.
    pub fn require_str(&mut self, key: &str) -> &mut Self {
        let err = match present(self.input, key) {
            None => Some(("missing", format!("{key} is required"))),
            Some(v) => match v.as_str() {
                Some(s) if !s.trim().is_empty() => None,
                Some(_) => Some(("empty", format!("{key} must not be empty"))),
                None => Some(("type", format!("{key} must be a string"))),
            },
        };
        self.push_opt(key, err);
        self
    }

    /// Require a string field whose value is one of `allowed`.
    pub fn require_enum(&mut self, key: &str, allowed: &[&str]) -> &mut Self {
        let err = match present(self.input, key).and_then(Value::as_str) {
            None => Some(unreadable(present(self.input, key), key, "a string")),
            Some(s) if allowed.contains(&s) => None,
            Some(_) => Some(("out_of_range", format!("{key} must be one of {allowed:?}"))),
        };
        self.push_opt(key, err);
        self
    }

    /// Require a 14-digit GS1 GTIN string with a valid check digit.
    pub fn require_gtin(&mut self, key: &str) -> &mut Self {
        let err = match present(self.input, key).and_then(Value::as_str) {
            None => Some(unreadable(present(self.input, key), key, "a string")),
            Some(g) => match check_gs1_key(g, 14) {
                Ok(()) => None,
                Err(Gs1KeyRejection::InvalidCheckDigit { .. }) => {
                    Some(("checksum", format!("{key} has an invalid GS1 check digit")))
                }
                Err(Gs1KeyRejection::InvalidFormat) => {
                    Some(("format", format!("{key} must be 14 digits")))
                }
            },
        };
        self.push_opt(key, err);
        self
    }

    /// Require an EN 18219:2026 clause 5 unique product identifier object.
    ///
    /// 🚨 **This replaces [`require_gtin`](Self::require_gtin) for product group
    /// data.** Product group records used to carry a bare top-level `gtin`, and
    /// every plugin required it. They now carry a `productIdentifier` object
    /// whose shape depends on the scheme that issued it, and the GTIN — when
    /// there is one at all — lives *inside* it:
    ///
    /// ```json
    /// { "productIdentifier": { "scheme": "gs1", "gtin": "09506000134352" } }
    /// ```
    ///
    /// A plugin still asking for `gtin` therefore reports *"gtin is required"*
    /// against data that identifies itself perfectly well. That is not a
    /// hypothetical: it is what every non-textile plugin did once the schemas
    /// moved, and because both host call sites discard a plugin error, the
    /// compliance determination silently stopped being made rather than failing
    /// loudly.
    ///
    /// # Why the scheme decides which field is checked
    ///
    /// Clause 5.1 offers three schemes as **alternatives, not a hierarchy**.
    /// Only scheme 1 is GS1-keyed, so only scheme 1 has a GTIN; schemes 2 and 3
    /// are self-issuing and carry a URL and a DID respectively. Validating a
    /// GTIN unconditionally would reject exactly the passports the identifier
    /// work exists to enable, which is the defect this method replaces.
    ///
    /// An unrecognised scheme is refused rather than skipped: a scheme string
    /// nobody has mapped is where an invented identifier passes unexamined.
    pub fn require_product_identifier(&mut self, key: &str) -> &mut Self {
        let identifier = present(self.input, key);
        let Some(object) = identifier.filter(|v| v.is_object()) else {
            self.push_opt(key, Some(unreadable(identifier, key, "an object")));
            return self;
        };
        let declared = present(object, "scheme");
        let Some(scheme) = declared.and_then(Value::as_str) else {
            let (code, message) = unreadable(declared, &format!("{key}.scheme"), "a string");
            self.push_at(format!("/{key}/scheme"), code, message);
            return self;
        };
        let unreadable_branch = |field: &str| match present(object, field) {
            None => (
                "missing",
                format!("{key}.{field} is required for scheme {scheme}"),
            ),
            Some(_) => ("type", format!("{key}.{field} must be a string")),
        };
        // Each arm names the one field its scheme is keyed on. The branch field
        // is required *because* the scheme was declared, so a missing one is
        // reported against the field, not against the scheme that implies it.
        let (field, err) = match scheme {
            "gs1" => (
                "gtin",
                match object.get("gtin").and_then(Value::as_str) {
                    None => Some(unreadable_branch("gtin")),
                    Some(g) => match check_gs1_key(g, 14) {
                        Ok(()) => None,
                        Err(Gs1KeyRejection::InvalidCheckDigit { .. }) => Some((
                            "checksum",
                            format!("{key}.gtin has an invalid GS1 check digit"),
                        )),
                        Err(Gs1KeyRejection::InvalidFormat) => {
                            Some(("format", format!("{key}.gtin must be 14 digits")))
                        }
                    },
                },
            ),
            "identificationLink" => (
                "url",
                match object.get("url").and_then(Value::as_str) {
                    None => Some(unreadable_branch("url")),
                    // Checked only to be an absolute http(s) URL with a host, in
                    // printable ASCII. EN IEC 61406 format rules are not applied,
                    // so passing is not a conformance claim — the schema says the
                    // same. A character outside ASCII is refused with its remedy
                    // and never converted: what is stored is what is printed.
                    Some(u) => match check_web_url(u) {
                        Ok(()) => None,
                        Err(WebUrlRejection::NotAnAbsoluteWebUrl) => {
                            Some(("format", format!("{key}.url must be an absolute URL")))
                        }
                        Err(WebUrlRejection::NonAsciiHost(c)) => Some((
                            "format",
                            format!(
                                "{key}.url has a non-ASCII character ({c:?}) in its host; write \
                                 the host in its ASCII (punycode) form"
                            ),
                        )),
                        Err(WebUrlRejection::NotPrintableAscii(c)) => Some((
                            "format",
                            format!(
                                "{key}.url has a character outside printable ASCII ({c:?}); \
                                 percent-encode it"
                            ),
                        )),
                    },
                },
            ),
            "did" => (
                "did",
                match object.get("did").and_then(Value::as_str) {
                    None => Some(unreadable_branch("did")),
                    // The method set is closed: a DID method no reader can
                    // resolve identifies nothing.
                    Some(d) => match check_did(d) {
                        Ok(()) => None,
                        Err(DidRejection::UnsupportedMethod(method)) => Some((
                            "format",
                            format!(
                                "{key}.did method '{method}' is not did:web, did:ethr or did:ebsi"
                            ),
                        )),
                        Err(DidRejection::EmptyMethodId) => Some((
                            "format",
                            format!("{key}.did names a method but no identifier"),
                        )),
                        Err(DidRejection::Malformed) => {
                            Some(("format", format!("{key}.did is not a well-formed W3C DID")))
                        }
                    },
                },
            ),
            other => {
                self.push_at(
                    format!("/{key}/scheme"),
                    "unknown",
                    format!("{key}.scheme '{other}' is not an EN 18219 clause 5 scheme"),
                );
                return self;
            }
        };
        if let Some((code, message)) = err {
            self.push_at(format!("/{key}/{field}"), code, message);
        }
        self
    }

    /// Require a recognized ISO 3166-1 alpha-2 country code.
    pub fn require_country(&mut self, key: &str) -> &mut Self {
        let err = match present(self.input, key).and_then(Value::as_str) {
            None => Some(unreadable(present(self.input, key), key, "a string")),
            Some(c) if c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase()) => {
                if dpp_rules::country_code_valid(c) {
                    None
                } else {
                    Some((
                        "invalid",
                        format!("{key} is not a recognized ISO 3166-1 alpha-2 code"),
                    ))
                }
            }
            Some(_) => Some((
                "format",
                format!("{key} must be a 2-letter uppercase country code"),
            )),
        };
        self.push_opt(key, err);
        self
    }

    /// Require a present, finite number greater than 0.
    pub fn require_positive(&mut self, key: &str) -> &mut Self {
        let err = match num(self.input, key) {
            None => Some(unreadable(present(self.input, key), key, "a finite number")),
            Some(v) if v <= 0.0 => Some(("out_of_range", format!("{key} must be greater than 0"))),
            Some(_) => None,
        };
        self.push_opt(key, err);
        self
    }

    /// Require a present, finite number greater than or equal to 0.
    pub fn require_non_negative(&mut self, key: &str) -> &mut Self {
        let err = match num(self.input, key) {
            None => Some(unreadable(present(self.input, key), key, "a finite number")),
            Some(v) if v < 0.0 => Some(("out_of_range", format!("{key} must be 0 or greater"))),
            Some(_) => None,
        };
        self.push_opt(key, err);
        self
    }

    /// Require a present, finite number in `[0, 100]`.
    pub fn require_pct(&mut self, key: &str) -> &mut Self {
        let err = match num(self.input, key) {
            None => Some(unreadable(
                present(self.input, key),
                key,
                "a number in 0..=100",
            )),
            Some(v) if !(0.0..=100.0).contains(&v) => {
                Some(("out_of_range", format!("{key} must be in 0..=100")))
            }
            Some(_) => None,
        };
        self.push_opt(key, err);
        self
    }

    /// Require a present whole number that is at least 1.
    pub fn require_positive_int(&mut self, key: &str) -> &mut Self {
        let err = match present(self.input, key) {
            None => Some(unreadable(None, key, "a whole number")),
            Some(v) => not_a_positive_int(v, key),
        };
        self.push_opt(key, err);
        self
    }

    /// If present (and non-null), the value must be an integer of at least 1.
    ///
    /// The optional counterpart of [`Self::require_positive_int`], for a field
    /// whose *presence* is conditional but whose *value*, once given, is still
    /// constrained. Deliberately not expressible as
    /// [`Self::optional_non_negative`], which would admit `0` and a fractional
    /// count.
    pub fn optional_positive_int(&mut self, key: &str) -> &mut Self {
        let err = present(self.input, key).and_then(|v| not_a_positive_int(v, key));
        self.push_opt(key, err);
        self
    }

    /// Require a present boolean.
    pub fn require_bool(&mut self, key: &str) -> &mut Self {
        let err = match present(self.input, key) {
            None => Some(("missing", format!("{key} is required"))),
            Some(v) if v.is_boolean() => None,
            Some(_) => Some(("type", format!("{key} must be a boolean"))),
        };
        self.push_opt(key, err);
        self
    }

    /// Require a present, non-empty array.
    pub fn require_non_empty_array(&mut self, key: &str) -> &mut Self {
        let err = match present(self.input, key).and_then(Value::as_array) {
            None => Some(unreadable(present(self.input, key), key, "an array")),
            Some(a) if a.is_empty() => Some(("empty", format!("{key} must not be empty"))),
            Some(_) => None,
        };
        self.push_opt(key, err);
        self
    }

    /// Require a present, non-empty object.
    ///
    /// The counterpart to [`require_non_empty_array`](Self::require_non_empty_array)
    /// for a schema-required field whose value is a nested object.
    ///
    /// 🚨 **Presence only. It does not reach inside.** `present` is
    /// `input.get(key)` with no path traversal, so nothing here can assert a
    /// field *within* the object; the nested `required` list is enforced by
    /// schema validation at publish and not at this tier. An empty object is
    /// refused because it satisfies "present" while carrying none of what made
    /// the field required.
    pub fn require_object(&mut self, key: &str) -> &mut Self {
        let err = match present(self.input, key).and_then(Value::as_object) {
            None => Some(unreadable(present(self.input, key), key, "an object")),
            Some(o) if o.is_empty() => Some(("empty", format!("{key} must not be empty"))),
            Some(_) => None,
        };
        self.push_opt(key, err);
        self
    }

    /// If present (and non-null), the value must be a finite number in `[0, 100]`.
    pub fn optional_pct(&mut self, key: &str) -> &mut Self {
        let err = match present(self.input, key) {
            None => None,
            Some(v) => match v.as_f64().filter(|n| n.is_finite()) {
                Some(n) if (0.0..=100.0).contains(&n) => None,
                Some(_) => Some(("out_of_range", format!("{key} must be in 0..=100"))),
                None => Some(("type", format!("{key} must be a number in 0..=100"))),
            },
        };
        self.push_opt(key, err);
        self
    }

    /// If present (and non-null), the value must be a finite number in `[min, max]`.
    ///
    /// For a field that is optional (its absence is meaningful) but must be
    /// bounded when supplied — e.g. a 0–10 repairability score.
    pub fn optional_range(&mut self, key: &str, min: f64, max: f64) -> &mut Self {
        let err = match present(self.input, key) {
            None => None,
            Some(v) => match v.as_f64().filter(|n| n.is_finite()) {
                Some(n) if (min..=max).contains(&n) => None,
                Some(_) => Some(("out_of_range", format!("{key} must be in {min}..={max}"))),
                None => Some(("type", format!("{key} must be a number in {min}..={max}"))),
            },
        };
        self.push_opt(key, err);
        self
    }

    /// If present (and non-null), the value must be an object whose `member` is a finite
    /// number in `[min, max]`.
    ///
    /// For a figure that is stated together with how it was found.
    pub fn optional_object_range(
        &mut self,
        key: &str,
        member: &str,
        min: f64,
        max: f64,
    ) -> &mut Self {
        let Some(object) = present(self.input, key) else {
            return self;
        };
        if !object.is_object() {
            self.push_opt(key, Some(unreadable(Some(object), key, "an object")));
            return self;
        }
        let name = format!("{key}.{member}");
        let stated = present(object, member);
        let err = match num(object, member) {
            Some(n) if (min..=max).contains(&n) => None,
            Some(_) => Some(("out_of_range", format!("{name} must be in {min}..={max}"))),
            None => Some(unreadable(
                stated,
                &name,
                &format!("a number in {min}..={max}"),
            )),
        };
        if let Some((code, message)) = err {
            self.push_at(format!("/{key}/{member}"), code, message);
        }
        self
    }

    /// If present (and non-null), the value must be a finite number ≥ 0.
    pub fn optional_non_negative(&mut self, key: &str) -> &mut Self {
        let err = match present(self.input, key) {
            None => None,
            Some(v) => match v.as_f64().filter(|n| n.is_finite()) {
                Some(n) if n >= 0.0 => None,
                Some(_) => Some(("out_of_range", format!("{key} must be 0 or greater"))),
                None => Some(("type", format!("{key} must be a finite number"))),
            },
        };
        self.push_opt(key, err);
        self
    }

    /// Finish validation, returning every collected error at once.
    pub fn finish(&mut self) -> Result<(), PluginError> {
        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(PluginError::ValidationErrors(std::mem::take(
                &mut self.errors,
            )))
        }
    }
}
