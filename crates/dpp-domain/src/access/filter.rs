//! Access filter engine — applies a `ProductGroupAccessPolicy` to a JSON document.

use crate::Audience;
use crate::passport::PASSPORT_PROOF_FIELDS;

use super::assessments::{drop_input_hashes, retain_notes, states};
use super::passport_view::may_see_payload_field;
use super::policy::{DocumentScope, ProductGroupAccessPolicy};

/// The result of a policy evaluation.
#[derive(Debug, Clone)]
pub struct PolicyDecision {
    /// The audience the document was filtered for.
    pub audience: Audience,
    /// Fields that were redacted (not visible to this caller).
    pub redacted_fields: Vec<String>,
    /// The filtered JSON document.
    pub filtered_data: serde_json::Value,
}

/// Filter a JSON document according to the product group access policy and the
/// caller's audience.
///
/// **Scope- and depth-aware, recursive:** every key — at every nesting depth,
/// including inside arrays of objects — is classified by
/// [`ProductGroupAccessPolicy::disclosure_for_key`] and removed when
/// [`Audience::may_see`] says that audience may not see its class. A field kept
/// at one level is still descended into, so a restricted field nested inside an
/// otherwise-public object cannot leak.
///
/// Which classes apply depends on **where** a key sits: a product group's schema
/// governs its own payload and stops there, while envelope classes apply
/// everywhere. See [`DocumentScope`] for why that boundary exists and what went
/// wrong without it. Within a scope, a key is classified by its **path** — the
/// chain of object keys leading to it — so a leaf name shared by a restricted
/// and a public object is no longer forced to mean one thing in both.
///
/// A language map is the exception: its keys are languages, not fields, so the walk stops at it and
/// its field's class covers it whole ([`ProductGroupAccessPolicy::is_language_map`]).
///
/// Visibility is a lattice, not a threshold: an `Authority` is not a superset of
/// a `LegitimateInterest` holder. Individual-item data (Annex XIII point 4) is
/// withheld from authorities, and conformity evidence (point 3) is withheld from
/// legitimate-interest holders. Redacted keys are reported as dotted paths
/// (e.g. `productGroupData.svhcSubstances`, `criticalRawMaterials[0].casNumber`).
///
/// What this filter withholds from `productGroupData`, it also takes out of the passport's
/// assessments: the hash over that data, and each note about a withheld field. It takes them out
/// only when it withholds something itself, so filtering a finished view again returns it as it
/// is, and the signature over it still fits. [`redact_passport`](super::redact_passport) makes a
/// view and is stricter: it never lets the hash through, because a missing hash would otherwise
/// say that something was withheld.
///
/// Non-object/array inputs are returned unchanged.
/// Filters a **whole passport** — a document whose root is the envelope, with
/// the product group's payload under `productGroupData`.
///
/// For a bare product-group payload handed in as its own root document — which
/// the resolver does, filtering the envelope and the payload in two passes —
/// use [`filter_by_audience_in_scope`] and say so. Getting that wrong is not a
/// cosmetic error: a payload filtered as an envelope has none of its product
/// group's classes applied, so every restricted field in it would be served.
pub fn filter_by_audience(
    data: &serde_json::Value,
    policy: &ProductGroupAccessPolicy,
    audience: Audience,
) -> PolicyDecision {
    filter_by_audience_in_scope(data, policy, audience, DocumentScope::Envelope)
}

/// Filter a document whose root sits in `root_scope`.
///
/// The scope cannot be inferred from the document: a bare product-group payload
/// and a passport envelope are both JSON objects, and only the caller knows
/// which it is holding. Passing the wrong one fails in the unsafe direction for
/// a payload — see [`filter_by_audience`].
pub fn filter_by_audience_in_scope(
    data: &serde_json::Value,
    policy: &ProductGroupAccessPolicy,
    audience: Audience,
    root_scope: DocumentScope,
) -> PolicyDecision {
    let mut redacted_fields = Vec::new();
    let mut segments: Vec<Option<String>> = Vec::new();
    let payload_from = match root_scope {
        DocumentScope::ProductGroupData => Some(0),
        DocumentScope::Envelope => None,
    };
    let mut filtered_data = filter_value(
        data,
        policy,
        audience,
        "",
        payload_from,
        &mut segments,
        &mut redacted_fields,
    );
    if root_scope == DocumentScope::Envelope {
        let withheld = |path: &String| {
            path.strip_prefix(PRODUCT_GROUP_DATA)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        };
        if redacted_fields.iter().any(withheld) {
            drop_input_hashes(&mut filtered_data, audience);
        }
        if let Some(payload) = data.get(PRODUCT_GROUP_DATA) {
            retain_notes(&mut filtered_data, |_, field| {
                field.is_empty()
                    || may_see_payload_field(policy, audience, field)
                    || !states(payload, field)
            });
        }
    }
    PolicyDecision {
        audience,
        redacted_fields,
        filtered_data,
    }
}

/// The envelope key below which a product group's own schema governs.
const PRODUCT_GROUP_DATA: &str = "productGroupData";

/// The envelope key holding personal-data statements, keyed by the field each one
/// describes.
const PERSONAL_DATA: &str = "personalData";

/// The statements whose described field `audience` may see. A statement is visible
/// only when that field is, so a restricted field's statement cannot outlive it.
fn visible_personal_data(
    statements: &serde_json::Value,
    policy: &ProductGroupAccessPolicy,
    audience: Audience,
) -> serde_json::Value {
    let Some(statements) = statements.as_object() else {
        return statements.clone();
    };
    serde_json::Value::Object(
        statements
            .iter()
            .filter(|(field, _)| may_see_payload_field(policy, audience, field))
            .map(|(field, statement)| (field.clone(), statement.clone()))
            .collect(),
    )
}

/// `payload_from` is how many of `segments` lead to the product group's payload, once the walk is
/// inside it, so what follows them is a position in that payload. `None` while still in the envelope.
///
/// A segment is an object key, or `None` for a step into an array.
fn filter_value(
    data: &serde_json::Value,
    policy: &ProductGroupAccessPolicy,
    audience: Audience,
    prefix: &str,
    payload_from: Option<usize>,
    segments: &mut Vec<Option<String>>,
    redacted: &mut Vec<String>,
) -> serde_json::Value {
    let scope = match payload_from {
        Some(_) => DocumentScope::ProductGroupData,
        None => DocumentScope::Envelope,
    };
    match data {
        serde_json::Value::Object(map) => {
            // One value, already covered by the class of the field that holds it.
            if let Some(from) = payload_from {
                let position: Vec<Option<&str>> =
                    segments[from..].iter().map(Option::as_deref).collect();
                if policy.is_language_map(&position, data) {
                    return data.clone();
                }
            }
            let mut filtered = serde_json::Map::new();
            for (key, value) in map {
                // A root proof is a compact JWS that carries its own payload, which
                // holds content this audience may not see. The proofs are dropped for
                // every audience; the serving layer attaches only the proof that
                // covers the view it returns.
                if prefix.is_empty()
                    && scope == DocumentScope::Envelope
                    && PASSPORT_PROOF_FIELDS.contains(&key.as_str())
                {
                    continue;
                }
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                // The classification path is object keys only. `prefix` carries
                // array indices too, because it is what a redaction is *reported*
                // as, and a reader needs the index to find the element.
                segments.push(Some(key.clone()));
                let borrowed: Vec<&str> = segments.iter().flatten().map(String::as_str).collect();
                let class = policy.disclosure_for_path(&borrowed, scope);
                drop(borrowed);
                // The key itself is classified in the scope it *sits* in; its
                // children are classified in the scope it *opens*. Crossing at
                // the child rather than the key is what keeps `productGroupData`
                // an envelope field — it is the passport's, not the product
                // group's, and a schema must not be able to reclassify the
                // container it is carried in.
                let child_payload_from =
                    payload_from.or_else(|| (key == PRODUCT_GROUP_DATA).then_some(segments.len()));
                if audience.may_see(class) {
                    let statements;
                    let value = if key == PERSONAL_DATA
                        && prefix.is_empty()
                        && scope == DocumentScope::Envelope
                    {
                        statements = visible_personal_data(value, policy, audience);
                        &statements
                    } else {
                        value
                    };
                    filtered.insert(
                        key.clone(),
                        filter_value(
                            value,
                            policy,
                            audience,
                            &path,
                            child_payload_from,
                            segments,
                            redacted,
                        ),
                    );
                } else {
                    redacted.push(path);
                }
                segments.pop();
            }
            serde_json::Value::Object(filtered)
        }
        // An array does not change scope: its items are the same thing its key
        // was, indexed. It adds no classification key either — an element sits
        // exactly where its key sits — so its segment is one the classification
        // skips and only a language map's position reads, while `prefix` gains
        // the index for reporting.
        serde_json::Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            segments.push(None);
            for (i, item) in items.iter().enumerate() {
                out.push(filter_value(
                    item,
                    policy,
                    audience,
                    &format!("{prefix}[{i}]"),
                    payload_from,
                    segments,
                    redacted,
                ));
            }
            segments.pop();
            serde_json::Value::Array(out)
        }
        other => other.clone(),
    }
}
