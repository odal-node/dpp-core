//! ProductGroup access policy types and disclosure-class lookup.

use dpp_rules::common::language::canonical_language_tag;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use crate::localized_text::marks_language_map;
use crate::{Disclosure, PASSPORT_FIELD_DISCLOSURE};

/// Maps JSON field names to their disclosure class.
///
/// Fields not listed fall back to [`Self::default_disclosure`]. Matching is by
/// **normalized leaf key name** (case- and separator-insensitive), so a policy
/// key `disassemblyInstructions` also covers a payload key
/// `disassembly_instructions` — closing the casing/nesting drift that let
/// restricted fields leak to the public audience.
///
/// **Keys are path suffixes, and the most specific match wins.** A key may name
/// a bare leaf (`svhcSubstances`) or a path (`anodeMaterial.weightPct`). A path
/// key applies only where those segments end the field's own path, so one leaf
/// name can carry different classes in different places.
///
/// That used to be impossible. Keyed by leaf alone, a name had to mean one thing
/// everywhere: battery's `materialComposition` and `criticalRawMaterial` both
/// declare `name` and `casNumber`, so classifying one of those positions
/// classified its twin, and the fail-closed tie-break resolved any disagreement
/// to the restrictive class — redacting Annex III content the public passport is
/// legally required to carry. **Over-redaction is not the safe direction when
/// the public view is an obligation.** The workaround was to restrict the
/// enclosing object instead and let the filter remove the whole subtree, which
/// worked — battery still does it, which is why nothing was ever mis-served —
/// but meant a nested field could not be classified on its own terms.
///
/// Both of those are `definitions` blocks reached by `$ref`, as is every shared
/// leaf in this crate's schemas. Path keys alone did not reach them: a
/// definition was walked at the root and kept bare-leaf keys, so the collision
/// survived. Following the pointer is what made the distinction expressible —
/// see `collect_disclosures`.
///
/// A one-segment key still matches at any depth, because a bare leaf is simply
/// the weakest suffix rather than a special case — so every policy written
/// before paths existed behaves exactly as it did.
///
/// Scope is a separate and still-enforced boundary: a class drawn from a product
/// group's schema does not reach the passport envelope however precisely it is
/// written. See [`DocumentScope`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductGroupAccessPolicy {
    /// Human-readable policy name (e.g., `"textile-v1.1"`).
    pub name: String,
    /// The product group this policy applies to.
    pub product_group: String,
    /// Map of JSON field name → disclosure class, **scoped to the product
    /// group's own data**.
    ///
    /// Built from the product group's schema, so its keys describe the contents
    /// of `productGroupData` and nothing else. It is consulted only for keys at
    /// or below that field — see [`DocumentScope`].
    ///
    /// It used to be consulted for *every* key at every depth, which meant a
    /// product group's classes were applied to the passport envelope as well.
    /// A field on the envelope whose nested key name happened to match a schema
    /// property inherited that property's class: an envelope timestamp named
    /// `recordedAt` was stripped from every public battery projection, because
    /// the battery schema declares its own `recordedAt` as individual-tier data.
    /// The names come from a schema that never described the envelope, so
    /// applying them there was never right.
    pub field_disclosure: HashMap<String, Disclosure>,
    /// Where the schema declares a language map (`x-multilingual`): the steps that lead there from the
    /// root of `productGroupData`, `Some` for a key in the schema's own spelling and `None` for a step
    /// into a list. In JSON, `["notes", null]` is a map in each item of `notes`. Read through
    /// [`Self::is_language_map`].
    ///
    /// Steps and not a dotted path, because a property may be called anything: in a path, one named
    /// with nothing or with a separator reads as another position, and a mark would open that one.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub language_map_paths: BTreeSet<Vec<Option<String>>>,
    /// Map of JSON field name → disclosure class that applies **anywhere** in
    /// the document.
    ///
    /// Envelope fields and universal conformity evidence: names that are not a
    /// product group's to define, and that mean the same thing wherever they
    /// appear. A signature is conformity evidence at any depth.
    #[serde(default)]
    pub envelope_disclosure: HashMap<String, Disclosure>,
    // NOTE: `ProductGroupAccessPolicy::from_schema` below reads the same classes out
    // of a *versioned* schema. Prefer it — see its doc comment.
    /// Class applied to fields **not** listed in `field_disclosure`. Defaults
    /// to `Public`, which counts for the envelope and below a listed field. A
    /// member at the top of the product data that is not listed is in no view.
    /// Set to a non-public class for a true default-deny (fail-closed) policy,
    /// where every public field must be explicitly listed as `Public`.
    #[serde(default = "disclosure_public")]
    pub default_disclosure: Disclosure,
    /// Envelope fields this product group's schema opens to the public,
    /// declared by its `x-public-envelope-fields` and drawn only from
    /// [`crate::disclosure::GROUP_OPENABLE_ENVELOPE_FIELDS`].
    ///
    /// Applied to the envelope key itself — a top-level key in envelope scope —
    /// and nowhere else, so a nested field sharing the name keeps its own class.
    #[serde(default)]
    pub public_envelope_fields: std::collections::BTreeSet<String>,
}

fn disclosure_public() -> Disclosure {
    Disclosure::Public
}

/// Where in a passport document a key sits, which decides whose classes apply.
///
/// A passport is two documents in one envelope: the fields every passport has,
/// and one product group's payload under `productGroupData`. Their field names
/// come from different places and are governed by different authorities — the
/// envelope's by this crate, the payload's by that product group's schema — and
/// nothing stops the two from choosing the same word.
///
/// They did. A schema-derived class was applied to any key of that name at any
/// depth, so an envelope field called `recordedAt` was withheld from the public
/// because *battery* declares a `recordedAt` as individual-tier data. The
/// document was then unreadable, which is how it was noticed; the same collision
/// on a field the reader does not immediately need would simply have gone
/// missing.
///
/// Deliberately a two-value scope rather than a full path matcher. The claim
/// being enforced is only that a product group's vocabulary stops at its own
/// payload — which is where the schema's authority stops — and a boundary
/// nobody has to write paths for cannot be written wrongly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DocumentScope {
    /// A passport envelope field. Only universally-scoped classes apply.
    Envelope,
    /// At or below `productGroupData`, where the product group's schema governs.
    ProductGroupData,
}

/// How many segments of `policy_key` match the tail of `path`, or `None` if it
/// is not a suffix of it at all.
///
/// A policy key is a dotted path (`materialComposition.name`) or a bare leaf
/// (`name`, which is the one-segment case). It matches when its segments align
/// with the last segments of `path`, each compared by [`keys_match_normalized`].
/// The returned count is the specificity — a longer match is a more precise
/// statement about where the field sits, and wins.
///
/// Suffix rather than full path so a class stays attached to the shape it
/// describes rather than to one position in one schema. A definition reused
/// under two parents keeps its meaning, and a policy written before nesting
/// existed keeps working.
///
/// # The leaf fallback, and why it is specificity zero
///
/// A caller that knows only a leaf name — [`ProductGroupAccessPolicy::disclosure_for_field`]
/// is the public one — cannot supply the path a nested key was recorded under.
/// Without a fallback, asking about `recordedAt` when the policy holds
/// `usageHistory.recordedAt` would find no match and return the default, and the
/// default is `Public`. **That is fail-open for restricted data**, reached by
/// asking an under-specified question rather than by any schema being wrong.
///
/// So a policy key longer than the query still matches on its final segment,
/// scoring `0`. Being the weakest score, it loses to every genuine suffix match,
/// and ties among leaf matches resolve to the most restrictive class. A question
/// that cannot distinguish two positions gets the conservative answer for both,
/// while the filter — which always has the real path — gets the precise one.
fn path_suffix_depth(policy_key: &str, path: &[&str]) -> Option<usize> {
    let key_segments = policy_key.split('.').count();

    if key_segments > path.len() {
        // Fall back to the leaf. `path` is never empty in practice — the filter
        // always pushes a key before classifying — but an empty one has no leaf
        // to compare and must not match anything.
        let (Some(key_leaf), Some(query_leaf)) = (policy_key.split('.').next_back(), path.last())
        else {
            return None;
        };
        return keys_match_normalized(key_leaf, query_leaf).then_some(0);
    }

    let tail = &path[path.len() - key_segments..];
    policy_key
        .split('.')
        .zip(tail.iter())
        .all(|(k, p)| keys_match_normalized(k, p))
        .then_some(key_segments)
}

/// Whether `a` and `b` are equal for field-matching purposes once both are
/// normalized — non-alphanumerics (`_`, `-`) dropped, case-folded, so
/// `disassemblyInstructions` == `disassembly_instructions` — without
/// allocating a `String` for either side. [`ProductGroupAccessPolicy::disclosure_for_path`]
/// runs this once per policy key, per document key, at every recursion depth of
/// [`super::filter::filter_by_classes`], so avoiding an allocation per
/// comparison matters there.
fn keys_match_normalized(a: &str, b: &str) -> bool {
    let mut a_chars = a.chars().filter(char::is_ascii_alphanumeric);
    let mut b_chars = b.chars().filter(char::is_ascii_alphanumeric);
    loop {
        match (a_chars.next(), b_chars.next()) {
            (Some(x), Some(y)) if x.eq_ignore_ascii_case(&y) => {}
            (None, None) => return true,
            _ => return false,
        }
    }
}

/// `key` as the rules are compared with it.
///
/// [`keys_match_normalized`] skips what does not count in a name, for every rule and every field
/// below. In a short name that costs nothing. A document can hold a name of a hundred thousand
/// dashes, so a long one is stripped of them once. One dash stays in front: the long name matches
/// the rules it matched before, and is never equal to a name that is looked up exactly.
pub(super) fn name_for_rules(key: &str) -> Cow<'_, str> {
    const SHORT: usize = 64;
    if key.len() <= SHORT {
        return Cow::Borrowed(key);
    }
    let counted = key.chars().filter(char::is_ascii_alphanumeric);
    Cow::Owned(std::iter::once('-').chain(counted).collect())
}

/// Universal conformity-evidence fields present on every published passport
/// payload (signatures, audit trails). Folded into each product group's policy so they
/// are not repeated in every manifest.
const COMMON_CONFORMITY: &[&str] = &[
    "jwsSignature",
    "complianceReport",
    "auditHistory",
    "supplyChainTrace",
];

/// [`COMMON_CONFORMITY`] as a map, for the universally-scoped half of a policy.
fn common_conformity() -> HashMap<String, Disclosure> {
    COMMON_CONFORMITY
        .iter()
        .map(|field| ((*field).to_owned(), Disclosure::Conformity))
        .collect()
}

/// Parse one `x-disclosure` token. `None` for anything that is no class.
fn parse_disclosure(token: &str) -> Option<Disclosure> {
    match token {
        "public" => Some(Disclosure::Public),
        "restricted" => Some(Disclosure::Restricted),
        "composition" => Some(Disclosure::Composition),
        "parts" => Some(Disclosure::Parts),
        "dismantling" => Some(Disclosure::Dismantling),
        "safety" => Some(Disclosure::Safety),
        "conformity" => Some(Disclosure::Conformity),
        "individual" => Some(Disclosure::Individual),
        _ => None,
    }
}

/// What [`collect_disclosures`] recorded, and whether the schema was read in full.
#[derive(Default)]
struct Collected {
    classes: HashMap<String, Disclosure>,
    language_map_paths: BTreeSet<Vec<Option<String>>>,
    visits: usize,
    refused: bool,
}

/// Node visits the walk may make before it gives up. A compact schema can reach one
/// definition through many `$ref`s, so the work is bounded explicitly rather than by
/// whatever the schema's shape happens to cost.
const MAX_SCHEMA_VISITS: usize = 100_000;

/// Record `class` for `key`, keeping the more restrictive of two declarations. Two
/// declarations that conflict refuse the schema: no single class is safe for both.
fn record_disclosure(out: &mut Collected, key: String, class: Disclosure) {
    match out.classes.entry(key) {
        std::collections::hash_map::Entry::Occupied(mut existing) => {
            if conflicting(*existing.get(), class) {
                out.refused = true;
            }
            let merged = existing.get().most_restrictive(class);
            existing.insert(merged);
        }
        std::collections::hash_map::Entry::Vacant(slot) => {
            slot.insert(class);
        }
    }
}

/// Whether each of the two classes has readers that the other has not, and no class is seen by
/// the readers of both alone. `Individual` stands so beside `Restricted`, its parts and
/// `Conformity`: a battery's purchaser reads none of those, and a repairer or an authority does
/// not read `Individual`. Two parts of `Restricted` do not conflict, because `Restricted` is
/// right for both.
fn conflicting(a: Disclosure, b: Disclosure) -> bool {
    (a == Disclosure::Individual && is_about_the_model(b))
        || (b == Disclosure::Individual && is_about_the_model(a))
}

/// Whether `class` is neither for everybody nor about the individual item.
fn is_about_the_model(class: Disclosure) -> bool {
    !matches!(class, Disclosure::Public | Disclosure::Individual)
}

/// Whether two rules that are one to the lookup, because it reads their names as the same, have
/// conflicting classes.
fn conflicting_spellings(classes: &HashMap<String, Disclosure>) -> bool {
    let named = |wanted: fn(Disclosure) -> bool| -> BTreeSet<String> {
        classes
            .iter()
            .filter(|(_, class)| wanted(**class))
            .map(|(rule, _)| {
                rule.chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '.')
                    .map(|c| c.to_ascii_lowercase())
                    .collect()
            })
            .collect()
    };
    !named(is_about_the_model).is_disjoint(&named(|class| class == Disclosure::Individual))
}

/// Subschema keywords [`collect_disclosures`] does not descend into, under both
/// their draft-07 names (`dependencies`, `additionalItems`) and the later ones.
const UNREAD_SUBSCHEMA_KEYWORDS: &[&str] = &[
    "patternProperties",
    "dependencies",
    "dependentSchemas",
    "additionalItems",
    "not",
    "prefixItems",
    "contains",
    "propertyNames",
    "unevaluatedProperties",
    "unevaluatedItems",
];

fn contains_disclosure_annotation(node: &serde_json::Value) -> bool {
    match node {
        serde_json::Value::Object(map) => {
            map.contains_key("x-disclosure") || map.values().any(contains_disclosure_annotation)
        }
        serde_json::Value::Array(items) => items.iter().any(contains_disclosure_annotation),
        _ => false,
    }
}

/// Whether `node` refers, at any depth, to a shared definition that states a class for itself.
///
/// The class of a property inside a definition is no matter here: it has a name to go by.
fn refers_to_a_class(node: &serde_json::Value, root: &serde_json::Value) -> bool {
    /// Whether `node` states a class for the value it describes: on itself, on its `items`, in a
    /// branch, or behind a reference that is not in `seen` yet.
    fn states_a_class(
        node: &serde_json::Value,
        root: &serde_json::Value,
        seen: &mut BTreeSet<String>,
    ) -> bool {
        let Some(map) = node.as_object() else {
            return false;
        };
        map.contains_key("x-disclosure")
            || resolve_local_ref(map, root).is_some_and(|(target, pointer)| {
                seen.insert(pointer) && states_a_class(target, root, seen)
            })
            || ["items", "if", "then", "else"]
                .into_iter()
                .filter_map(|key| map.get(key))
                .chain(
                    ["allOf", "anyOf", "oneOf"]
                        .into_iter()
                        .filter_map(|key| map.get(key)?.as_array())
                        .flatten(),
                )
                .any(|child| states_a_class(child, root, seen))
    }

    fn search(
        node: &serde_json::Value,
        root: &serde_json::Value,
        seen: &mut BTreeSet<String>,
    ) -> bool {
        match node {
            serde_json::Value::Object(map) => {
                (map.contains_key("$ref") && states_a_class(node, root, seen))
                    || map.values().any(|child| search(child, root, seen))
            }
            serde_json::Value::Array(items) => items.iter().any(|child| search(child, root, seen)),
            _ => false,
        }
    }

    search(node, root, &mut BTreeSet::new())
}

/// Resolve a local `$ref` — `#/definitions/x`, `#/$defs/x` — against the schema
/// root. Non-local and unresolvable pointers yield `None`.
///
/// Only same-document pointers are followed. A `$ref` to another file names a
/// document this crate does not have, and inventing a class for a shape it
/// cannot read is worse than leaving the definition's bare-leaf key to cover it.
fn resolve_local_ref<'a>(
    node: &serde_json::Map<String, serde_json::Value>,
    root: &'a serde_json::Value,
) -> Option<(&'a serde_json::Value, String)> {
    let pointer = node.get("$ref").and_then(serde_json::Value::as_str)?;
    let path = pointer.strip_prefix('#')?;
    let target = root.pointer(path)?;
    Some((target, pointer.to_owned()))
}

/// What [`collect_disclosures`] does with a language map mark where it stands.
#[derive(Clone)]
enum LanguageMaps {
    /// The declaration always applies, at this position, written as
    /// [`ProductGroupAccessPolicy::language_map_paths`] writes it. A class goes by its keys alone; a
    /// map also needs its lists, because a schema can describe a list and an object at one key and
    /// mark only one of them.
    Record(Vec<Option<String>>),
    /// The declaration applies only when a condition holds. Reading the mark always would open an
    /// ordinary object where it does not, so the schema is refused.
    Refuse,
    /// The position is not named here: a shared definition, whose marks are read where a `$ref`
    /// uses it, or a key the document chooses.
    Ignore,
}

impl LanguageMaps {
    /// One step further: `Some` to a key, `None` into a list.
    fn after(&self, step: Option<&str>) -> Self {
        let mut next = self.clone();
        if let Self::Record(position) = &mut next {
            position.push(step.map(str::to_owned));
        }
        next
    }

    fn in_a_branch(&self) -> Self {
        match self {
            Self::Record(_) => Self::Refuse,
            other => other.clone(),
        }
    }
}

/// Why a node that [`collect_disclosures`] walks has no key a class could go by.
#[derive(Clone, Copy, PartialEq)]
enum Unnamed {
    /// A shared definition. Each `$ref` to it records the class where it stands.
    Definition,
    /// The payload itself, or a value under a key the document chooses. No rule can name it.
    Nothing,
}

/// Walk every `properties` map in a schema and record each declared class.
///
/// Descends through nested `properties`, array `items`, `additionalProperties`,
/// the `definitions` / `$defs` blocks, the `allOf` / `anyOf` / `oneOf`
/// combinators, and local `$ref` pointers.
///
/// # Keys are paths, not bare leaf names
///
/// A property nested at `materialComposition.name` is recorded under that
/// dotted path rather than under `name`. Recording the leaf alone meant one name
/// carried one class for the whole document, and collapsing a collision took the
/// more restrictive class for both — over-redacting Annex III content the public
/// view is required to carry. Over-redaction is not the safe direction here.
///
/// Only `properties` adds a segment. Array `items` and the `allOf` / `anyOf` /
/// `oneOf` combinators describe the *same* position as their parent, so they add
/// none — which matches the filter, where an array index is not a path segment
/// either.
///
/// # A class counts wherever it is written
///
/// On the property, on its `items`, on the target of its `$ref`, or in a branch: all of them
/// describe the same position, and the most restrictive one holds. A class this walk cannot
/// read, a misspelt one for example, or one that has no key to go by, refuses the schema. Read
/// past, it would leave the field to `default_disclosure`, which is `Public`.
///
/// # A definition is recorded twice, deliberately
///
/// `definitions` / `$defs` blocks are walked at the **empty path**, giving their
/// properties bare-leaf keys, *and* every local `$ref` is followed so the same
/// properties are recorded again under the path of whatever referred to them.
/// Battery's `materialComposition` is `$ref`'d from `anodeMaterial`,
/// `cathodeMaterial` and `electrolyteMaterial`, so its `name` lands as
/// `anodeMaterial.name`, `cathodeMaterial.name`, `electrolyteMaterial.name` —
/// and as bare `name`.
///
/// The two serve different purposes and neither replaces the other.
///
/// The **referring paths** are what make a definition's class positional. Two
/// definitions declaring the same leaf now yield distinct keys, so
/// `criticalRawMaterials.name` can be `Public` while `anodeMaterial.name` is
/// `Restricted`, which by-leaf keying could not express: the collision merged to
/// the restrictive class and redacted both.
///
/// The **bare-leaf key is the floor**, and dropping it would be a leak. This walk
/// descends `properties`, `items`, `additionalProperties`, the three combinators
/// and `$ref`, and nothing else — not `patternProperties`, `if` / `then` /
/// `else`, `not`, or `dependentSchemas`. A definition reached only from one of
/// those would have no referring path recorded at all, and with no bare-leaf key
/// its class would vanish and the field would fall to `default_disclosure`,
/// which is `Public`. Keeping the leaf means an unreachable reference
/// over-applies rather than under-applies. Since a referring path always scores
/// higher than the one-segment leaf, the floor never overrides a position that
/// was named explicitly.
///
/// A cyclic `$ref` cannot loop this function: `active_refs` holds the pointers
/// on the current descent and a pointer already there is not re-entered.
///
/// A path declared twice with **different** classes keeps the more restrictive
/// one — the fail-closed tie-break, now reachable mainly where one definition is
/// referred to from two places whose own classes differ.
fn collect_disclosures(
    node: &serde_json::Value,
    path: &str,
    root: &serde_json::Value,
    active_refs: &mut Vec<String>,
    out: &mut Collected,
    maps: &LanguageMaps,
    unnamed: Option<Unnamed>,
) {
    let Some(object) = node.as_object() else {
        return;
    };
    out.visits += 1;
    if out.refused || out.visits > MAX_SCHEMA_VISITS {
        out.refused = true;
        return;
    }

    if let Some(written) = object.get("x-disclosure") {
        match written.as_str().and_then(parse_disclosure) {
            Some(class) if unnamed.is_none() => record_disclosure(out, path.to_owned(), class),
            Some(_) if unnamed == Some(Unnamed::Definition) => {}
            _ => {
                out.refused = true;
                return;
            }
        }
    }

    // A language map is one value, so nothing beneath the mark is a field. A class written there
    // could never be applied, and refuses the schema.
    match marks_language_map(object) {
        Ok(false) => {}
        Ok(true) if !object.values().any(contains_disclosure_annotation) => {
            match maps {
                LanguageMaps::Record(position) if !position.is_empty() => {
                    out.language_map_paths.insert(position.clone());
                }
                LanguageMaps::Ignore => {}
                // A mark on the payload itself would call all of its fields one text.
                LanguageMaps::Record(_) | LanguageMaps::Refuse => out.refused = true,
            }
            return;
        }
        Ok(true) | Err(_) => {
            out.refused = true;
            return;
        }
    }

    // A `$ref` describes the position its holder occupies, so the target is
    // walked at `path` unchanged — the same rule `items` follows, and why
    // `items: { $ref: ... }` lands a definition on the array's own path.
    if let Some((target, pointer)) = resolve_local_ref(object, root)
        && !active_refs.iter().any(|seen| seen == &pointer)
    {
        active_refs.push(pointer);
        collect_disclosures(target, path, root, active_refs, out, maps, unnamed);
        active_refs.pop();
    }

    if let Some(properties) = object.get("properties").and_then(|p| p.as_object()) {
        for (name, prop) in properties {
            // A dot is the segment separator in a policy path. A property whose name
            // contains one would be read as two segments, and its own rule could
            // never match it.
            if name.contains('.') {
                out.refused = true;
                continue;
            }
            let child_path = if path.is_empty() {
                name.clone()
            } else {
                format!("{path}.{name}")
            };
            collect_disclosures(
                prop,
                &child_path,
                root,
                active_refs,
                out,
                &maps.after(Some(name)),
                None,
            );
        }
    }

    // An array element sits at the same path its key does — the filter does not
    // treat an index as a segment either — so `items` carries `path` unchanged.
    // Only the position of a language map records the step.
    // The draft-07 tuple form, an array of schemas, is not read, so an annotation
    // in it refuses the schema like one under an unread keyword.
    if let Some(child) = object.get("items") {
        if child.is_array() {
            if contains_disclosure_annotation(child) || refers_to_a_class(child, root) {
                out.refused = true;
            }
        } else {
            collect_disclosures(
                child,
                path,
                root,
                active_refs,
                out,
                &maps.after(None),
                unnamed,
            );
        }
    }

    // A map's values sit one segment deeper than the map, under a key chosen by
    // the document rather than the schema. No static path can name that segment,
    // so carrying `path` here would record a key no document can match and the
    // field would fall to the `Public` default. These restart at the empty path
    // instead and keep bare-leaf keys, which match at any depth.
    if let Some(child) = object.get("additionalProperties") {
        collect_disclosures(
            child,
            "",
            root,
            active_refs,
            out,
            &LanguageMaps::Ignore,
            Some(Unnamed::Nothing),
        );
    }

    // Walked at the root as the floor described above, independently of whether
    // any `$ref` above reached them.
    for key in ["definitions", "$defs"] {
        if let Some(block) = object.get(key).and_then(|b| b.as_object()) {
            for definition in block.values() {
                collect_disclosures(
                    definition,
                    "",
                    root,
                    active_refs,
                    out,
                    &LanguageMaps::Ignore,
                    Some(Unnamed::Definition),
                );
            }
        }
    }

    // A conditional branch describes the object its parent does. Its rules are
    // collected unconditionally: a restriction that applies only sometimes is
    // applied always, which is the safe error. A language map mark is the
    // opposite, because it stops the classes beneath it from being asked for.
    for key in ["if", "then", "else"] {
        if let Some(child) = object.get(key) {
            collect_disclosures(
                child,
                path,
                root,
                active_refs,
                out,
                &maps.in_a_branch(),
                unnamed,
            );
        }
    }

    // A disclosure annotation beneath a keyword this walk does not read could never
    // reach the policy, so the schema is refused rather than read as Public.
    for key in UNREAD_SUBSCHEMA_KEYWORDS {
        if object.get(*key).is_some_and(|child| {
            contains_disclosure_annotation(child) || refers_to_a_class(child, root)
        }) {
            out.refused = true;
        }
    }

    // Combinators describe the same object their parent does, so they add no
    // segment.
    for key in ["allOf", "anyOf", "oneOf"] {
        // Every branch of `allOf` applies; one of the others may not.
        let maps = if key == "allOf" {
            maps.clone()
        } else {
            maps.in_a_branch()
        };
        if let Some(branches) = object.get(key).and_then(|b| b.as_array()) {
            for branch in branches {
                collect_disclosures(branch, path, root, active_refs, out, &maps, unnamed);
            }
        }
    }
}

impl ProductGroupAccessPolicy {
    /// The policy for the schema version a passport was validated against.
    ///
    /// **The constructor to reach for.** A passport stores its
    /// `schema_version`, so passing that here filters it by the same disclosure
    /// classes that produced its frozen signatures — for the life of the
    /// passport, whatever the current version later says. See
    /// [`Self::from_schema`] for why that matters.
    ///
    /// Returns `None` when the product group or version is unknown to the registry, so
    /// an unrecognised pair fails closed rather than serving an all-public view.
    /// Takes the version as a string so a caller holding a `Passport` can pass
    /// `passport.schema_version` directly, and so consumers need no `semver`
    /// dependency of their own. An unparseable version yields `None`, the same
    /// as an unknown one — both fail closed.
    ///
    /// A policy is kept once it has been read out of its schema: a schema of this build does
    /// not change while it runs, and reading a large one takes milliseconds, which every
    /// served view would pay. Calls that ask for the same one before it is kept each read it,
    /// and get the same. A pair that is unknown is not kept.
    #[must_use]
    pub fn for_schema_version(product_group_key: &str, version: &str) -> Option<Self> {
        type Kept = HashMap<(String, String), Arc<ProductGroupAccessPolicy>>;
        static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(Mutex::default);
        let kept = || KEPT.lock().unwrap_or_else(PoisonError::into_inner);

        let pair = (product_group_key.to_owned(), version.to_owned());
        let known = kept().get(&pair).cloned();
        if let Some(policy) = known {
            return Some((*policy).clone());
        }
        let parsed: semver::Version = version.parse().ok()?;
        let registry = crate::schemas::VersionedSchemaRegistry::new();
        let json = registry.get(product_group_key, &parsed)?;
        let policy = Self::from_schema(product_group_key, version, json)?;
        kept().insert(pair, Arc::new(policy.clone()));
        Some(policy)
    }

    /// The policy for a **whole passport** at a given schema version: the
    /// product group's own classes, plus the envelope's.
    ///
    /// [`Self::for_schema_version`] reads a product group's schema, so its
    /// envelope classes are only the universal conformity ones — a passport
    /// envelope field such as `batchId` is not in a product group's schema and
    /// is therefore unclassified by it, which
    /// [`Self::disclosure_for_path`] then resolves to
    /// [`Self::default_disclosure`], `Public`. Filtering a full passport through
    /// that policy serves every envelope field.
    ///
    /// So a caller holding a whole passport needs both halves, and composing
    /// them is not a judgement call: envelope classes come from
    /// [`Self::passport_default`] and the payload's from the schema. Written
    /// here because two callers now need it and a composition done twice is a
    /// composition that can disagree with itself.
    ///
    /// Returns `None` on the same terms as [`Self::for_schema_version`] — an
    /// unknown product group or an unparseable version fails closed. So does a schema
    /// that gives a field the name of an envelope field with other readers.
    #[must_use]
    pub fn for_passport(product_group_key: &str, version: &str) -> Option<Self> {
        Self::for_schema_version(product_group_key, version)?.with_the_envelope()
    }

    /// The policy for a whole passport whose product data this policy, made from its schema,
    /// describes.
    pub(super) fn with_the_envelope(self) -> Option<Self> {
        let product_group = self;
        let mut policy = Self::passport_default();
        policy.name = product_group.name.clone();
        policy.product_group = product_group.product_group.clone();
        policy.field_disclosure = product_group.field_disclosure;
        policy.language_map_paths = product_group.language_map_paths;
        policy.public_envelope_fields = product_group.public_envelope_fields;
        (!policy.changes_the_readers_of_a_field()).then_some(policy)
    }

    /// Whether the floor of the envelope takes a product field from the readers its schema
    /// gives it and shows it to others.
    ///
    /// The floor holds for a name at any depth. A field marked `individual` and named
    /// `serialNumber`, which is `restricted` in the envelope, would be `restricted`: data on
    /// the individual item for every repairer and authority. No class is right for both, so
    /// such a schema has no policy.
    fn changes_the_readers_of_a_field(&self) -> bool {
        self.field_disclosure.iter().any(|(field, class)| {
            let path: Vec<_> = field.split('.').collect();
            self.envelope_disclosure.iter().any(|(envelope, floor)| {
                conflicting(*class, *floor) && path_suffix_depth(envelope, &path).is_some()
            })
        })
    }

    /// Build the policy from a **specific schema version's** own `x-disclosure`
    /// annotations, rather than from the catalog's single unversioned map.
    ///
    /// # Why this exists
    ///
    /// A passport's signatures are frozen at publish; the bytes each one covers
    /// are produced at *serve* time by whichever policy is in force then. The
    /// catalog carries **one** disclosure map against **many** schema versions,
    /// so the day a delegated act reclassifies a field — `restricted` →
    /// `public` is the move these acts make — the view served for an
    /// already-published passport gains a field its frozen signature never
    /// covered. Verification then fails for every affected passport at once and
    /// is indistinguishable from tampering.
    ///
    /// A schema version, by contrast, is already stored **on the passport** and
    /// already authoritative for reads (`resolve_schema_version` returns the
    /// stored one). Reading disclosure from there means a passport is always
    /// filtered by the same classes that produced its signature, permanently,
    /// with no extra field and no new machinery. A reclassification becomes a
    /// new schema version — which is correct rather than costly: changing who
    /// may see a field changes what the document means.
    ///
    /// # Why the annotation lives on the property
    ///
    /// Co-location. A field and its access class are declared in the same
    /// object, so a field cannot be added without its disclosure slot appearing
    /// in the same diff — and `every_property_declares_a_valid_disclosure_class`
    /// turns that into a build-time guarantee. The catalog map has no such
    /// property: a field added without an entry silently defaults to public,
    /// which for Annex XIII point 2, 3 or 4 content is a leak.
    ///
    /// # Every depth, not only the top level
    ///
    /// Annotations are collected from **every** `properties` map in the schema —
    /// nested objects, array `items`, and the `definitions`/`$defs` blocks that
    /// `$ref` pulls in — not just the root one.
    ///
    /// Reading only the root was a silent hole: [`super::filter::filter_by_classes`]
    /// classifies keys at every nesting depth, so a nested property fell to
    /// `default_disclosure` — `Public` — no matter what it declared. A field
    /// annotated `restricted` in the place this doc comment tells an author to
    /// put it was served to anyone, and neither build-time gate looked deep
    /// enough to notice. Nothing leaked, because every nested property then in
    /// the tree sat under a public parent and was correctly public anyway; the
    /// defect was that annotating one correctly would not have helped.
    ///
    /// Returns `None` if the schema is absent or is not a JSON object with
    /// `properties`, if it states no class at all, and if it states one that this
    /// cannot read, that has no field to go by or that contradicts another, be it
    /// the one a signature or an audit trail of that name has in every passport. An
    /// unparseable schema must not silently produce an all-public policy, and a
    /// misspelt class not a public field.
    #[must_use]
    pub fn from_schema(product_group_key: &str, version: &str, schema_json: &str) -> Option<Self> {
        let schema: serde_json::Value = serde_json::from_str(schema_json).ok()?;
        // The root `properties` map is still required: a schema without one is
        // not a shape this policy can describe, and guessing is how an
        // unparseable product group ends up all-public.
        schema.get("properties")?.as_object()?;

        let mut collected = Collected::default();
        let mut active_refs: Vec<String> = Vec::new();
        collect_disclosures(
            &schema,
            "",
            &schema,
            &mut active_refs,
            &mut collected,
            &LanguageMaps::Record(Vec::new()),
            Some(Unnamed::Nothing),
        );
        // A schema that cannot be read in full yields no policy. A partial one would
        // leave the fields it missed to the Public default. Nor does one that classifies
        // nothing: a policy without classes for the payload is one that knows no schema.
        if collected.refused
            || collected.classes.is_empty()
            || conflicting_spellings(&collected.classes)
        {
            return None;
        }
        let field_disclosure = collected.classes;
        let language_map_paths = collected.language_map_paths;

        // An opening outside the allow-list refuses the whole policy rather
        // than being skipped: skipping would leave the schema reading as though
        // it opened something, and failing closed is what every other
        // unreadable schema here already does.
        let mut public_envelope_fields = std::collections::BTreeSet::new();
        if let Some(opened) = schema.get("x-public-envelope-fields") {
            for field in opened.as_array()? {
                let field = field.as_str()?;
                if !crate::disclosure::GROUP_OPENABLE_ENVELOPE_FIELDS.contains(&field) {
                    return None;
                }
                public_envelope_fields.insert(field.to_owned());
            }
        }

        let policy = Self {
            name: format!("{product_group_key}-{version}"),
            product_group: product_group_key.to_owned(),
            field_disclosure,
            language_map_paths,
            envelope_disclosure: common_conformity(),
            default_disclosure: Disclosure::Public,
            public_envelope_fields,
        };
        (!policy.changes_the_readers_of_a_field()).then_some(policy)
    }

    /// Default access policy for top-level passport fields (product group-agnostic).
    ///
    /// **Invariant — no mutable-after-publish *compliance content* may sit at
    /// `Public`.** The public view is what a passport's public signature is
    /// computed over, so `Public` content that changes after publish makes the
    /// served body stop verifying against its own signature. Content that must
    /// stay re-writable post-publish is therefore classified *up*, out of the signed
    /// public payload — see `lintResult` below.
    ///
    /// **The exemption, stated so it is not read as an oversight.** Lifecycle
    /// metadata — `status`, `publishedAt`, `updatedAt`, `qrCodeUrl` — is `Public`
    /// *and* mutable after publish. That is consistent only because a conforming
    /// server serves the **signed payload**, not the live row: what it emits is
    /// frozen at publish time and therefore agrees with the attached signature by
    /// construction. A server that redacts the live row into a public view and
    /// attaches the publish-time proof to it reintroduces exactly the divergence
    /// this invariant exists to prevent, for these fields and any future one.
    pub fn passport_default() -> Self {
        let mut envelope_disclosure = common_conformity();
        for (field, class) in PASSPORT_FIELD_DISCLOSURE {
            envelope_disclosure.insert((*field).to_owned(), *class);
        }
        Self {
            name: "passport-v1.0".into(),
            product_group: "passport".into(),
            // No product group's schema is in play here, so there is nothing
            // this policy could say about a payload it cannot identify.
            field_disclosure: HashMap::new(),
            language_map_paths: BTreeSet::new(),
            envelope_disclosure,
            default_disclosure: Disclosure::Public,
            // Openings belong to a product group; this policy has none in play.
            public_envelope_fields: std::collections::BTreeSet::new(),
        }
    }

    /// Get the disclosure class for a key, given where in the document it sits.
    ///
    /// The scope decides which map is consulted, and that is the whole point:
    /// [`DocumentScope::Envelope`] never reaches the product group's schema
    /// classes, because those names describe `productGroupData` and were only
    /// ever meaningful there.
    ///
    /// Both scopes consult [`Self::envelope_disclosure`]. Those names — a
    /// signature, an audit trail — are not a product group's to define and mean
    /// the same thing at any depth, so a product-group payload cannot reclassify
    /// one by declaring a property with the same name.
    #[must_use]
    pub fn disclosure_for_key(&self, key: &str, scope: DocumentScope) -> Disclosure {
        self.disclosure_for_path(&[key], scope)
    }

    /// Get the disclosure class for a key, given the full path of object keys
    /// that leads to it.
    ///
    /// `path` is the chain of **object keys** from the document root to the key
    /// being classified, innermost last. Array indices are not segments — an
    /// element sits where its key sits — so
    /// `criticalRawMaterials[0].casNumber` is
    /// `["criticalRawMaterials", "casNumber"]`.
    ///
    /// # Most specific wins
    ///
    /// A policy key matches when its own segments are a **suffix** of `path`,
    /// compared with the same case- and separator-insensitive normalization used
    /// for bare names. The match with the most segments wins.
    ///
    /// That is what lets one leaf name carry different classes in different
    /// places. Battery's `materialComposition` and `criticalRawMaterial` both
    /// declare `name` and `casNumber`; keyed by leaf alone, one class had to
    /// cover both positions, and any disagreement resolved to the restrictive
    /// one — redacting Annex III content from the public view, which the
    /// regulation requires it to carry. Over-redaction is not the safe direction
    /// when the public passport is a legal obligation.
    ///
    /// Both are `definitions` blocks, so the paths that separate them
    /// (`anodeMaterial.name` against `criticalRawMaterials.name`) exist only
    /// because `collect_disclosures` follows `$ref`. A path matcher over a
    /// walk that stopped at the definitions block would have left this exact
    /// case where it was.
    ///
    /// A single-segment policy key still matches at any depth, because a
    /// one-segment suffix is the weakest match rather than a special case. Every
    /// policy written before paths existed therefore behaves exactly as it did.
    ///
    /// # Ties
    ///
    /// Two policy keys of equal specificity that both match resolve to the
    /// **most restrictive** class. `field_disclosure` is keyed by literal name
    /// but matched after normalization, so `jwsSignature` and `jws_signature` can
    /// both answer one lookup; taking whichever `HashMap` iteration reached first
    /// made a disclosure verdict vary between calls in one process, which is
    /// fatal for content-binding. Ambiguity resolves the safe way, and the same
    /// way every time.
    ///
    /// # Opened envelope fields
    ///
    /// A top-level envelope key the product group has opened — see
    /// [`Self::public_envelope_fields`] — is `Public`, ahead of everything
    /// above. Anchored to that one position: the same name one level down, or
    /// inside `productGroupData`, is classified as it always was.
    #[must_use]
    pub fn disclosure_for_path(&self, path: &[&str], scope: DocumentScope) -> Disclosure {
        let names: Vec<_> = path.iter().map(|key| name_for_rules(key)).collect();
        let names: Vec<&str> = names.iter().map(|name| &**name).collect();
        self.disclosure_for_names(&names, scope)
    }

    /// [`Self::disclosure_for_path`], for whoever walks a document and has made each key a
    /// [`name_for_rules`] on the way.
    pub(super) fn disclosure_for_names(&self, path: &[&str], scope: DocumentScope) -> Disclosure {
        if scope == DocumentScope::Envelope
            && let [key] = path
            && self.public_envelope_fields.contains(*key)
        {
            return Disclosure::Public;
        }

        let scoped = match scope {
            DocumentScope::ProductGroupData => Some(&self.field_disclosure),
            DocumentScope::Envelope => None,
        };

        let mut best: Option<(usize, Disclosure)> = None;
        for (policy_key, class) in scoped
            .into_iter()
            .chain(std::iter::once(&self.envelope_disclosure))
            .flat_map(|map| map.iter())
        {
            let Some(depth) = path_suffix_depth(policy_key, path) else {
                continue;
            };
            best = Some(match best {
                None => (depth, *class),
                Some((best_depth, _)) if depth > best_depth => (depth, *class),
                Some((best_depth, best_class)) if depth == best_depth => {
                    (best_depth, best_class.most_restrictive(*class))
                }
                Some(kept) => kept,
            });
        }

        // The universal conformity fields are a floor. A product rule that names one
        // of them more openly does not make it visible to a wider audience, nor to
        // another one.
        let class = best.map_or(self.default_disclosure, |(_, class)| class);
        self.envelope_disclosure
            .iter()
            .filter(|(policy_key, _)| path_suffix_depth(policy_key, path).is_some())
            .fold(class, |acc, (_, floor)| {
                if conflicting(acc, *floor) {
                    *floor
                } else {
                    acc.most_restrictive(*floor)
                }
            })
    }

    /// Whether anybody said who may see `key`, a member at the top of the product data.
    ///
    /// Such a member that no rule names falls to the default class. Where that is `Public`, whoever
    /// makes a view leaves the member out, for every audience, because an unclassified field is
    /// not more disclosable to a reader with a credential. The default cannot simply be another
    /// one: this policy also covers the envelope, whose public fields no schema declares.
    ///
    /// Only a rule of one segment names it. A class on something inside the member says nothing
    /// about the member, not even where the two have one name. Below the top nobody has to be
    /// asked: a member there is visible only to who may see the field that holds it. The tag
    /// `productGroup` is no property of a schema and always counts, and so does everything in a
    /// policy without classes for the payload, which knows no schema.
    pub(super) fn accounts_for(&self, key: &str) -> bool {
        let key = &*name_for_rules(key);
        key == "productGroup"
            || self.default_disclosure != Disclosure::Public
            || self.field_disclosure.is_empty()
            || self
                .field_disclosure
                .keys()
                .chain(self.envelope_disclosure.keys())
                .any(|rule| !rule.contains('.') && keys_match_normalized(rule, key))
    }

    /// Whether `value`, found at `path` below `productGroupData`, is a language map: one text,
    /// keyed by the languages it is stated in.
    ///
    /// Whoever walks a document asks this before stepping into an object. A language map is one
    /// value, so its field's class covers it whole. Its keys are chosen by the document, and
    /// classified as field names they would answer to rules written for something else: `se-AL`
    /// is `seal` once the separator is dropped, an authority-only envelope field.
    ///
    /// `path` leads there from the root of the payload, innermost last and without
    /// `productGroupData` itself: `Some` for an object key, `None` for a step into a list. Unlike in
    /// [`Self::disclosure_for_path`] the lists count, so a map in a list and a map on its own are
    /// two positions, and a mark on one does not open the other. Keys are compared **as written**,
    /// unlike a policy key: `noteText` answers to a rule for `note_text`, and is still not the map
    /// that name declares.
    ///
    /// `false` leaves the walk to classify each key as usual. That is the answer for anything but
    /// texts keyed by language, so nothing nested at the position is served on the map's class,
    /// and for a map in which a rule names one of the languages, so that rule still applies. The
    /// other languages of that map then take the class any unlisted key takes, not the map's.
    #[must_use]
    pub fn is_language_map(&self, path: &[Option<&str>], value: &serde_json::Value) -> bool {
        // A rule names the entry when its last segment matches the tag and the segments before it, as
        // far as it has any, are the ones that lead here. A rule that is a bare name has nothing to
        // say it means this map, so it has to be written like a tag: `seal` is a field.
        let ruled = |tag: &str| {
            self.field_disclosure
                .keys()
                .chain(self.envelope_disclosure.keys())
                .any(|rule| {
                    let mut steps = rule.rsplit('.');
                    steps.next().is_some_and(|leaf| {
                        keys_match_normalized(leaf, tag)
                            && (leaf.len() == tag.len() || rule.contains('.'))
                    }) && steps
                        .zip(path.iter().rev().flatten())
                        .all(|(step, key)| keys_match_normalized(step, key))
                })
        };
        self.language_map_paths.iter().any(|declared| {
            declared
                .iter()
                .map(Option::as_deref)
                .eq(path.iter().copied())
        }) && value.as_object().is_some_and(|entries| {
            entries.iter().all(|(tag, text)| {
                text.is_string() && canonical_language_tag(tag).is_ok() && !ruled(tag)
            })
        })
    }

    /// Get the disclosure class for a field, matched by normalized key name
    /// (case/separator-insensitive). Unlisted fields fall back to
    /// `default_disclosure`.
    ///
    /// Answers for a key **inside the product group's data**, which is the scope
    /// its classes were written for. Prefer [`Self::disclosure_for_key`] and say
    /// which scope you mean; this is kept because asking "what class does this
    /// product group give this field" is a legitimate question on its own.
    ///
    /// **Deterministic when more than one key matches.** `field_disclosure` is
    /// keyed by the literal name but matched after normalization, so two
    /// distinct keys — `jwsSignature` and `jws_signature` — can both answer one
    /// lookup. Taking the first match meant taking whichever one `HashMap`
    /// iteration reached first, which is unspecified and reseeded per map: the
    /// same passport, policy and audience could be answered `Conformity` on one
    /// call and `Public` on the next, in one process. A disclosure verdict that
    /// varies per map instance also makes the served field set unstable, which
    /// is fatal for content-binding.
    ///
    /// So every match is considered and the **most restrictive** wins. Ambiguity
    /// resolves the safe way, and it resolves the same way every time.
    #[must_use]
    pub fn disclosure_for_field(&self, field_name: &str) -> Disclosure {
        self.disclosure_for_key(field_name, DocumentScope::ProductGroupData)
    }

    /// How many members the object at `path` can hold that this policy classes above
    /// `Public`: the number of digests an issuer's `_sd` array for that object has to
    /// reach for a passport that carries none of them to look like one that carries
    /// them all.
    ///
    /// `path` is the chain of object keys from the root of the scope's document to the
    /// object, innermost last. It is empty for the passport itself under
    /// [`DocumentScope::Envelope`], and empty for `productGroupData` under
    /// [`DocumentScope::ProductGroupData`], where the schema's keys are written from.
    /// Array indices are not segments, as in [`Self::disclosure_for_path`]: the objects
    /// in an array sit at the array's own path.
    ///
    /// # Counted at the position, not by suffix
    ///
    /// [`Self::disclosure_for_path`] matches a key against the tail of a path, so a bare
    /// name classes a member at any depth. This counts the other way, from the keys: a
    /// key `usageHistory.recordedAt` counts for the object at `["usageHistory"]` and for
    /// no other, and a bare name counts for the object at `[]`, where a schema's
    /// top-level properties sit. Counting a bare name at every depth would pad each
    /// nested object with the names of all the others.
    ///
    /// That makes the count an upper bound at the root. The schema walk also records a
    /// shared definition's properties as bare names, so a name that belongs to a
    /// definition is counted there as well as where the definition is used. A count
    /// above the number a passport can hold costs decoys, and hides nothing less.
    ///
    /// # Counted at the class the issuer hides it at
    ///
    /// The keys say which members an object can hold, and not which of them are hidden:
    /// that is [`Self::disclosure_for_path`], the lookup the issuer makes for each member
    /// it meets, and it raises a universal conformity field such as `jwsSignature` above
    /// whatever class a schema gave it, at any depth. A member counts when that lookup
    /// puts it above `Public`, so a schema that declares `container.jwsSignature` public
    /// still has it counted, and the count cannot fall below what the issuer hides.
    ///
    /// Members are counted by the name a key writes. `recordedAt` and `recorded_at` are
    /// two members of a document, and an issuer hides both when both are there, even
    /// though a policy lookup treats them as one name. Counting both overshoots for a
    /// document that uses one spelling, which costs a decoy and hides nothing less.
    ///
    /// # What `0` means
    ///
    /// `0` says the policy names no such member at this position, and it also says it
    /// cannot tell: a policy that classes unlisted fields above `Public` has no limit to
    /// count, and a position the schema does not describe, such as the entries of a map,
    /// has no keys. A caller treats `0` as "no count" and falls back to a bucket.
    #[must_use]
    pub fn concealable_members(&self, path: &[&str], scope: DocumentScope) -> usize {
        if self.default_disclosure != Disclosure::Public {
            return 0;
        }

        // The names the policy writes for this position, whatever class it gives them.
        let mut names: Vec<&str> = Vec::new();
        match scope {
            DocumentScope::Envelope if path.is_empty() => {
                names.extend(
                    self.envelope_disclosure
                        .keys()
                        .filter(|key| !key.contains('.'))
                        .map(String::as_str),
                );
            }
            DocumentScope::Envelope => {}
            DocumentScope::ProductGroupData => {
                for key in self.field_disclosure.keys() {
                    let mut segments: Vec<&str> = key.split('.').collect();
                    let Some(leaf) = segments.pop() else { continue };
                    let here = segments.len() == path.len()
                        && segments
                            .iter()
                            .zip(path)
                            .all(|(segment, step)| keys_match_normalized(segment, step));
                    if here {
                        names.push(leaf);
                    }
                }
            }
        }
        names.sort_unstable();
        names.dedup();

        names
            .into_iter()
            .filter(|name| {
                let mut member = path.to_vec();
                member.push(name);
                self.disclosure_for_path(&member, scope) != Disclosure::Public
            })
            .count()
    }
}
