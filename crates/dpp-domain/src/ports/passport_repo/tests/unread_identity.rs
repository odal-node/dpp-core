//! The identity lookup fails closed on an unreadable record of the identity's own product group.

use super::super::port::*;
use super::common::{InMemoryRepo, draft_passport};

use crate::error::DppError;
use crate::passport::Passport;
use crate::product::ProductIdentity;
use crate::product_group::{ProductGroup, ProductGroupData};

/// A draft whose product-group data this build cannot type, under `group`.
fn unread_draft(group: ProductGroup) -> Passport {
    let mut passport = draft_passport("Unread");
    passport.product_group = group.clone();
    passport.product_group_data = Some(ProductGroupData::Unread {
        product_group: group,
        payload: serde_json::json!({ "productGroup": "battery" }),
        reason: "the typed model refuses this payload".to_owned(),
    });
    passport
}

fn identity(group: ProductGroup) -> ProductIdentity {
    ProductIdentity {
        product_group: group,
        identifier: "09506000134352".into(),
        batch_id: None,
        serial_number: None,
    }
}

#[tokio::test]
async fn default_find_by_identity_refuses_an_unread_record_of_its_group() {
    let repo = InMemoryRepo::default();
    repo.create(unread_draft(ProductGroup::Battery))
        .await
        .unwrap();

    match repo
        .find_by_identity(&identity(ProductGroup::Battery))
        .await
    {
        Err(DppError::Validation(errors)) => {
            assert_eq!(errors.errors[0].field, "/productGroupData");
            assert!(
                errors.errors[0].message.starts_with("not evaluated"),
                "{}",
                errors.errors[0].message
            );
        }
        other => panic!("an unread record of the same group must not read as absent: {other:?}"),
    }
}

#[tokio::test]
async fn default_find_by_identity_ignores_an_unread_record_of_another_group() {
    let repo = InMemoryRepo::default();
    repo.create(unread_draft(ProductGroup::Textile))
        .await
        .unwrap();

    assert!(
        repo.find_by_identity(&identity(ProductGroup::Battery))
            .await
            .unwrap()
            .is_none()
    );
}
