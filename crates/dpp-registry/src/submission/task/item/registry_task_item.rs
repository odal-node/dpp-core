//! [`RegistryTaskItem`] — what happened to one item of a task.

use serde::{Deserialize, Serialize};

use super::{ItemOutcome, SubmissionItemData};
use crate::submission::{TaskMessage, TaskType};

/// The evidence for one item of a task, from
/// [`TASK_ITEMS_PATH_TEMPLATE`](crate::TASK_ITEMS_PATH_TEMPLATE).
///
/// 📄 **Published**, *DPP Activity Dashboard Service API* 2.0.0.
///
/// An item is matched to what was sent by
/// [`SubmissionItemData::unique_product_identifier`], or by
/// [`task_item_index`](Self::task_item_index).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryTaskItem {
    /// The task the item belongs to.
    pub task_id: String,
    /// The item's position in the task, from `0`.
    pub task_item_index: u32,
    /// The kind of task.
    pub task_type: TaskType,
    /// What came of this item, see [`item_outcome`](Self::item_outcome).
    pub outcome_message: TaskMessage,
    /// The individual findings, as why an item is not compliant.
    ///
    /// Their codes are not [`REGISTRATION_ERROR_CODES`](crate::REGISTRATION_ERROR_CODES),
    /// which are the web client's: the published example writes
    /// `UPI_NOT_RESOLVABLE` where the client has `NOT_RESOLVABLE_UPI`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outcome_details: Vec<TaskMessage>,
    /// The item's identifiers, for a registration or a correction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specific_task_item_data: Option<SubmissionItemData>,
}

impl RegistryTaskItem {
    /// The item's outcome code, read. `None` where the message carries no code.
    #[must_use]
    pub fn item_outcome(&self) -> Option<ItemOutcome> {
        self.outcome_message.code.clone().map(ItemOutcome::from)
    }
}
