//! Access filter engine — applies a `ProductGroupAccessPolicy` to a JSON document.

use crate::Audience;
use crate::passport::PASSPORT_PROOF_FIELDS;

use super::assessments::{drop_input_hashes, may_see_noted_field, retain_notes};
use super::passport_view::{is_about_a_field_left_out, may_see_payload_field};
use super::policy::{DocumentScope, ProductGroupAccessPolicy, name_for_rules};

/// The result of a policy evaluation.
#[derive(Debug, Clone)]
pub struct PolicyDecision {
    /// The audience the document was filtered for.
    pub audience: Audience,
    /// Fields that were redacted (not visible to this caller), in the order of the document.
    ///
    /// Holds at most 1 MiB of text, which no real passport comes near. What goes beyond it is
    /// withheld and not listed.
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
/// A member at the top of the product data that no rule of the policy names is withheld from every
/// audience, because nobody has said who may see it. Below the top, a member that no rule names
/// goes where the field that holds it goes. A policy without a schema
/// ([`ProductGroupAccessPolicy::passport_default`]) knows no product data and leaves it as it is.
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
    let mut walk = Walk {
        policy,
        audience,
        at: String::new(),
        segments: Vec::new(),
        names: Vec::new(),
        redacted: Vec::new(),
        reported: 0,
        withheld_payload: false,
    };
    let payload_from = match root_scope {
        DocumentScope::ProductGroupData => Some(0),
        DocumentScope::Envelope => None,
    };
    let mut filtered_data = walk.filter(data, payload_from);
    if root_scope == DocumentScope::Envelope && walk.withheld_payload {
        drop_input_hashes(&mut filtered_data, audience);
        retain_notes(&mut filtered_data, |_, steps| {
            may_see_noted_field(policy, audience, &data[PRODUCT_GROUP_DATA], steps)
        });
    }
    PolicyDecision {
        audience,
        redacted_fields: walk.redacted,
        filtered_data,
    }
}

/// The envelope key below which a product group's own schema governs.
const PRODUCT_GROUP_DATA: &str = "productGroupData";

/// The envelope key holding personal-data statements, keyed by the field each one
/// describes.
pub(super) const PERSONAL_DATA: &str = "personalData";

/// The statements whose described field `audience` may see. A statement is visible
/// only when that field is, so a restricted field's statement cannot outlive it.
fn visible_personal_data(
    statements: &serde_json::Value,
    payload: &serde_json::Value,
    policy: &ProductGroupAccessPolicy,
    audience: Audience,
) -> serde_json::Value {
    let Some(statements) = statements.as_object() else {
        return statements.clone();
    };
    serde_json::Value::Object(
        statements
            .iter()
            .filter(|(field, _)| {
                may_see_payload_field(policy, audience, field)
                    && !is_about_a_field_left_out(policy, payload, field)
            })
            .map(|(field, statement)| (field.clone(), statement.clone()))
            .collect(),
    )
}

/// The most text a report of withheld fields holds, in bytes.
///
/// A real passport reports a few kilobytes. A document made of one long name with many fields
/// below it would repeat that name for each of them, and so make the report many hundred times
/// its own size.
const MAX_REPORT: usize = 1 << 20;

/// One walk over a document, for one audience.
struct Walk<'a> {
    policy: &'a ProductGroupAccessPolicy,
    audience: Audience,
    /// Where the walk is, written as a withheld field is reported.
    at: String,
    /// The same place for the policy. A segment is an object key, or `None` for a step into an
    /// array.
    segments: Vec<Option<String>>,
    /// The keys among `segments`, as the rules are compared with them.
    names: Vec<String>,
    redacted: Vec<String>,
    /// The bytes of text in `redacted`, with what was too much for it.
    reported: usize,
    /// Whether the walk withheld `productGroupData` or anything in it.
    withheld_payload: bool,
}

impl Walk<'_> {
    /// `payload_from` is how many of `segments` lead to the product group's payload, once the walk
    /// is inside it, so what follows them is a position in that payload. `None` while still in the
    /// envelope.
    fn filter(
        &mut self,
        data: &serde_json::Value,
        payload_from: Option<usize>,
    ) -> serde_json::Value {
        match data {
            serde_json::Value::Object(map) => self.filter_object(data, map, payload_from),
            // An array does not change scope: its items are the same thing its key
            // was, indexed. It adds no classification key either — an element sits
            // exactly where its key sits — so its segment is one the classification
            // skips and only a language map's position reads, while `at` gains
            // the index for reporting.
            serde_json::Value::Array(items) => {
                let end = self.at.len();
                self.segments.push(None);
                let mut out = Vec::with_capacity(items.len());
                for (index, item) in items.iter().enumerate() {
                    self.at.push_str(&format!("[{index}]"));
                    out.push(self.filter(item, payload_from));
                    self.at.truncate(end);
                }
                self.segments.pop();
                serde_json::Value::Array(out)
            }
            other => other.clone(),
        }
    }

    fn filter_object(
        &mut self,
        data: &serde_json::Value,
        map: &serde_json::Map<String, serde_json::Value>,
        payload_from: Option<usize>,
    ) -> serde_json::Value {
        // One value, already covered by the class of the field that holds it.
        if let Some(from) = payload_from {
            let position: Vec<Option<&str>> =
                self.segments[from..].iter().map(Option::as_deref).collect();
            if self.policy.is_language_map(&position, data) {
                return data.clone();
            }
        }
        let is_payload = payload_from == Some(self.segments.len());
        let is_envelope = self.segments.is_empty() && payload_from.is_none();
        let end = self.at.len();
        let mut filtered = serde_json::Map::new();
        for (key, value) in map {
            // A root proof is a compact JWS that carries its own payload, which
            // holds content this audience may not see. The proofs are dropped for
            // every audience; the serving layer attaches only the proof that
            // covers the view it returns.
            if is_envelope && PASSPORT_PROOF_FIELDS.contains(&key.as_str()) {
                continue;
            }
            if end > 0 {
                self.at.push('.');
            }
            self.at.push_str(key);
            self.segments.push(Some(key.clone()));
            self.names.push(name_for_rules(key).into_owned());
            // The key itself is classified in the scope it *sits* in; its
            // children are classified in the scope it *opens*. Crossing at
            // the child rather than the key is what keeps `productGroupData`
            // an envelope field — it is the passport's, not the product
            // group's, and a schema must not be able to reclassify the
            // container it is carried in.
            let child_payload_from =
                payload_from.or_else(|| (key == PRODUCT_GROUP_DATA).then_some(self.segments.len()));
            if self.may_see_here(payload_from) && (!is_payload || self.policy.accounts_for(key)) {
                let kept = if is_envelope && key == PERSONAL_DATA {
                    let visible = visible_personal_data(
                        value,
                        &data[PRODUCT_GROUP_DATA],
                        self.policy,
                        self.audience,
                    );
                    self.filter(&visible, child_payload_from)
                } else {
                    self.filter(value, child_payload_from)
                };
                filtered.insert(key.clone(), kept);
            } else {
                self.withhold(child_payload_from.is_some());
            }
            self.names.pop();
            self.segments.pop();
            self.at.truncate(end);
        }
        serde_json::Value::Object(filtered)
    }

    /// Whether the audience may see the class of the key the walk stands on.
    ///
    /// The classification path is object keys only. `at` carries array indices too, because a
    /// reader of the report needs the index to find the element.
    fn may_see_here(&self, payload_from: Option<usize>) -> bool {
        let scope = match payload_from {
            Some(_) => DocumentScope::ProductGroupData,
            None => DocumentScope::Envelope,
        };
        let names: Vec<&str> = self.names.iter().map(String::as_str).collect();
        self.audience
            .may_see(self.policy.disclosure_for_names(&names, scope))
    }

    /// Report the place the walk stands on. What is withheld does not depend on the report.
    fn withhold(&mut self, in_payload: bool) {
        self.withheld_payload |= in_payload;
        self.reported = self.reported.saturating_add(self.at.len());
        if self.reported <= MAX_REPORT {
            self.redacted.push(self.at.clone());
        }
    }
}
