//! Helpers the access tests share.

use crate::{Disclosure, DisclosureSet};

use super::super::filter::filter_by_classes_in_scope;
use super::super::policy::{DocumentScope, ProductGroupAccessPolicy};

/// Filter a **bare product-group payload** — a document whose root is already
/// inside `productGroupData`, which is how the resolver filters it on its second
/// pass. Says so explicitly, because a payload filtered as an envelope would have
/// none of its product group's classes applied and would serve every restricted
/// field in it.
pub(super) fn filter_payload(
    data: &serde_json::Value,
    policy: &ProductGroupAccessPolicy,
    classes: DisclosureSet,
) -> super::super::filter::PolicyDecision {
    filter_by_classes_in_scope(data, policy, classes, DocumentScope::ProductGroupData)
}

/// The policy for a product group's current schema version — the path a served
/// passport actually takes.
pub(super) fn current_policy(product_group: &str) -> ProductGroupAccessPolicy {
    let reg = crate::schemas::VersionedSchemaRegistry::new();
    let (version, _) = reg
        .latest(product_group)
        .expect("product_group has a schema");
    ProductGroupAccessPolicy::for_schema_version(product_group, &version.to_string())
        .expect("current version yields a policy")
}

pub(super) fn battery_policy() -> ProductGroupAccessPolicy {
    current_policy("battery")
}

/// A policy from `schema`, with every unlisted field withheld from the public. `None` when the schema
/// is refused.
pub(super) fn default_restricted(schema: &serde_json::Value) -> Option<ProductGroupAccessPolicy> {
    let mut policy = ProductGroupAccessPolicy::from_schema("test", "1.0.0", &schema.to_string())?;
    policy.default_disclosure = Disclosure::Restricted;
    Some(policy)
}
