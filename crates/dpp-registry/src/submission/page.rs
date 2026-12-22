//! [`Page`] — one page of a list the registry answers with.

use serde::{Deserialize, Serialize};

/// One page of a list: the tasks at [`TASKS_PATH`](crate::TASKS_PATH), or the
/// items of one task.
///
/// 📄 **Published** as `PageMetadata` with a `content` array.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    /// The page's number, from `0`.
    pub page: u32,
    /// The page size asked for.
    pub size: u32,
    /// How many elements the query matches, over all pages.
    pub total_elements: u64,
    /// This page's elements.
    pub content: Vec<T>,
}
