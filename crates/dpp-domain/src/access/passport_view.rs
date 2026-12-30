//! [`redact_passport`] — the view of a whole passport for one set of classes.
//!
//! # Why this is not a method on `Passport`
//!
//! It was one, and that is how the leak happened. `Passport` sits below this
//! module on the tier ladder, so an inherent `redact` could not reach
//! [`filter_by_classes`] without pointing an import down the ladder. It
//! therefore grew its own redaction — a second implementation of a
//! compliance-critical rule, with nothing proving the two agreed. They did not:
//! the copy served `seal`, `publicJwsSignature` and `disclosureSignatures` to
//! every audience, because those had no disclosure class and absent defaulted to
//! public.
//!
//! Redaction is the access layer's job. Putting it here lets it use the one
//! filter, and the ladder now enforces that rather than merely suggesting it.

use std::collections::BTreeSet;

use crate::disclosure::DisclosureSet;
use crate::passport::{PASSPORT_PROOF_FIELDS, Passport, PassportView};

use super::assessments::{LINT_RESULT, drop_input_hashes, may_see_noted_field, retain_notes};
use super::policy::name_for_rules;
use super::{DocumentScope, ProductGroupAccessPolicy, filter_by_classes};

/// Return the JSON view of `passport` that shows `classes`.
///
/// The set for a reader is [`ProductGroup::classes_for`](crate::ProductGroup::classes_for), asked
/// of the passport's own group.
///
/// Six rules, in order:
///
/// 1. **Proofs never travel in a view.** Every key in
///    [`PASSPORT_PROOF_FIELDS`] is removed for every audience, without
///    exception. A view is a payload; whoever serves it attaches the one
///    proof that covers exactly the bytes being sent. See that constant for
///    why this is not expressible as a disclosure class.
/// 2. **Envelope fields follow [`crate::disclosure::PASSPORT_FIELD_DISCLOSURE`]**, applied
///    through the shared scope-aware filter so a product group's schema can
///    never reclassify an envelope field by declaring a property of the same
///    name. The one exception is explicit: a schema may open a field named in
///    [`crate::disclosure::GROUP_OPENABLE_ENVELOPE_FIELDS`] to the public, and
///    only at the top-level envelope key.
/// 3. **Product-group data follows the policy for *this passport's* schema
///    version**, not the catalog's current one.
/// 4. **A statement about personal data goes where its field goes, and never
///    to the public.** Each entry of `personalData` is about one field of
///    `productGroupData`, and is kept only for an audience that may see that
///    field. No single class could express that, since the fields differ in
///    class. The public never receives one, because even a statement that
///    nothing is held tells a reader whether personal data about one item
///    exists. See [`crate::personal_data`].
/// 5. **An assessment gives away nothing about a field the audience may not
///    see.** `complianceResult.inputHash` covers the whole of
///    `productGroupData`, so it is in no view: with the rest of the data at
///    hand, a hidden value can be guessed and checked against it. A note about
///    one field, in `complianceResult`, goes where the field
///    goes. A passport published before this rule keeps what its signature
///    covers.
/// 6. **`lintResult` is in no view.** It is the operator's own note on how plausible
///    their data looks, and no act makes it part of a passport. It may also be
///    written again after publishing
///    ([`RETENTION_MUTABLE_FIELDS`](crate::RETENTION_MUTABLE_FIELDS)), and a signed
///    view that holds it would then no longer match the passport.
///
/// # Why there is no `catalog` parameter
///
/// There used to be, and it resolved the policy through the catalog's single
/// unversioned disclosure map. A passport's signatures are frozen over the
/// redaction that produced them, so filtering by whatever that map says
/// *today* applies rules that may postdate the signature: the served body and
/// its proof then disagree for reasons no reader can distinguish from
/// tampering, and one reclassification breaks verification for every
/// already-published passport at once.
///
/// The passport carries its own [`schema_version`](Passport::schema_version), so
/// the correct version is never the caller's to supply — and with no
/// parameter there is no way to supply the wrong one.
///
/// # Failing closed
///
/// An unknown product group, or a schema version this build does not carry,
/// resolves to no policy. Product-group data is then reduced to its
/// `productGroup` tag for **every** audience rather than served unfiltered:
/// without per-field classes this crate cannot tell which fields are safe to
/// expose, so it exposes none. Envelope fields still apply, because they are
/// version-independent.
#[must_use]
pub fn redact_passport(passport: &Passport, classes: DisclosureSet) -> PassportView {
    let value = match serde_json::to_value(passport) {
        Ok(v) => v,
        Err(_) => return PassportView(serde_json::Value::Null),
    };

    // The whole-passport policy at the version this record was validated
    // against: the product group's own per-field tiers and envelope openings,
    // over the envelope defaults. `None` is the fail-closed signal below.
    //
    // Composed by `for_passport` rather than here. The two were composed
    // separately, and a composition done twice is one that can disagree with
    // itself — this view and a credential issued from the same passport would
    // then disclose different fields.
    let product_group_key = passport.product_group.catalog_key();
    let resolved =
        ProductGroupAccessPolicy::for_passport(product_group_key, &passport.schema_version);
    let policy = resolved
        .clone()
        .unwrap_or_else(ProductGroupAccessPolicy::passport_default);

    let mut view = filter_by_classes(&value, &policy, classes).filtered_data;

    if let Some(obj) = view.as_object_mut() {
        // Rule 1. Unconditional, and last, so nothing above can reintroduce
        // one by classing it Public.
        for proof in PASSPORT_PROOF_FIELDS {
            obj.remove(*proof);
        }

        // Rule 6.
        obj.remove(LINT_RESULT);

        // `product_group_data` is `Option` with no skip, so `None` serialises
        // as an explicit `null`. A view should not carry a key whose value is
        // "there is nothing here" — drop it rather than serve a null.
        if obj
            .get("productGroupData")
            .is_some_and(serde_json::Value::is_null)
        {
            obj.remove("productGroupData");
        }

        // Rule 3's fail-closed half. Keyed on the *policy*, not on whether
        // the catalog knows the product group: a known group at an unknown
        // schema version resolves to no policy, and a group-only check would
        // wave it through with every field public.
        // Where there is a policy, the filter has left out what it does not classify.
        if resolved.is_none()
            && let Some(product_group_data) = obj.get("productGroupData")
            && let Some(tag) = product_group_data.get("productGroup").cloned()
        {
            obj.insert(
                "productGroupData".to_owned(),
                serde_json::json!({ "productGroup": tag }),
            );
        }

        // Rule 4. Rebuilt from the passport rather than from what the filter
        // kept, so the envelope class the filter applied can only ever have
        // removed statements, never decided which ones survive.
        obj.remove("personalData");
        if classes != DisclosureSet::PUBLIC
            && resolved.is_some()
            && let Some(visible) =
                visible_statements(passport, &value["productGroupData"], &policy, classes)
        {
            obj.insert("personalData".to_owned(), visible);
        }
    }

    // Rule 5. Without a policy nobody can say who may see a field, so only a note
    // about no single field is left.
    drop_input_hashes(&mut view, classes);
    let data = ProductData::new(&value["productGroupData"]);
    retain_notes(&mut view, |_, steps| {
        steps.is_empty()
            || resolved
                .as_ref()
                .is_some_and(|policy| may_see_noted_field(policy, classes, &data, steps))
    });

    PassportView(view)
}

/// A passport's product data, to ask what a dotted path in the document is about.
///
/// A key can hold a dot itself, so `a.b` may be about a member of that name as well as about `b` in
/// the member `a`. Where it may be about both, the stricter of the two decides.
pub(super) struct ProductData<'a> {
    pub(super) value: &'a serde_json::Value,
    /// The lengths of the keys that hold a dot. A path is looked up at these alone, because a
    /// hostile document can hold a path and a key for each of thousands of dots.
    dotted: BTreeSet<usize>,
}

impl<'a> ProductData<'a> {
    pub(super) fn new(value: &'a serde_json::Value) -> Self {
        let keys = value.as_object().into_iter().flat_map(|data| data.keys());
        Self {
            value,
            dotted: keys
                .filter(|key| key.contains('.'))
                .map(String::len)
                .collect(),
        }
    }

    /// The members at the top that `path` may be about.
    pub(super) fn members_meant(&self, path: &str) -> impl Iterator<Item = &str> {
        let first = path.find('.').unwrap_or(path.len());
        std::iter::once(first)
            .chain(self.dotted.range(..=path.len()).copied())
            .filter(|end| matches!(path.as_bytes().get(*end), None | Some(b'.')))
            .filter_map(|end| self.value.as_object()?.get_key_value(path.get(..end)?))
            .map(|(key, _)| key.as_str())
    }

    /// Whether a view for `classes` holds every member that `path` may be about.
    ///
    /// A member that is not there counts as held: a finished view says nothing about what was left
    /// out of it, and has to stay as it was signed.
    pub(super) fn may_see_members_meant(
        &self,
        policy: &ProductGroupAccessPolicy,
        classes: DisclosureSet,
        path: &str,
    ) -> bool {
        self.members_meant(path).all(|key| {
            let names = ["productGroupData", &*name_for_rules(key)];
            let class = policy.disclosure_for_names(&names, DocumentScope::ProductGroupData);
            policy.accounts_for(key) && classes.contains(class)
        })
    }
}

/// Whether a view for `classes` shows the field of `data` at the dotted path `field`:
/// every key on the way to it must be visible, and the filter makes that same walk.
/// A personal-data statement about a field is visible only when the field is. Shared
/// with [`filter_by_classes`], so the two cannot disagree.
pub(super) fn may_see_payload_field(
    policy: &ProductGroupAccessPolicy,
    classes: DisclosureSet,
    data: &ProductData<'_>,
    field: &str,
) -> bool {
    if !data.may_see_members_meant(policy, classes, field) {
        return false;
    }
    let names: Vec<_> = std::iter::once("productGroupData")
        .chain(field.split('.'))
        .map(name_for_rules)
        .collect();
    let path: Vec<&str> = names.iter().map(|name| &**name).collect();
    (1..=path.len()).all(|depth| {
        let scope = if depth == 1 {
            DocumentScope::Envelope
        } else {
            DocumentScope::ProductGroupData
        };
        classes.contains(policy.disclosure_for_names(&path[..depth], scope))
    })
}

/// The passport's personal-data statements that a view for `classes` shows, as JSON, or
/// `None` when it may see none.
///
/// A statement is kept when the audience may see every key on the way to its
/// field: `productGroupData` itself, classified as an envelope field, and then
/// each segment of the field's dotted path inside it. That is the walk
/// [`filter_by_classes`] makes, so a statement survives exactly when the field
/// it describes would.
fn visible_statements(
    passport: &Passport,
    payload: &serde_json::Value,
    policy: &ProductGroupAccessPolicy,
    classes: DisclosureSet,
) -> Option<serde_json::Value> {
    let data = ProductData::new(payload);
    let visible: serde_json::Map<String, serde_json::Value> = passport
        .personal_data
        .iter()
        .filter(|(field, _)| may_see_payload_field(policy, classes, &data, field))
        .filter_map(|(field, statement)| {
            serde_json::to_value(statement)
                .ok()
                .map(|value| (field.clone(), value))
        })
        .collect();
    (!visible.is_empty()).then_some(serde_json::Value::Object(visible))
}
