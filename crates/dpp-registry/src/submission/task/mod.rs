//! A task on the registry's dashboard, and the evidence for each of its items.
//!
//! 📄 **Published**, *DPP Activity Dashboard Service API* 2.0.0.

mod item;
mod kind;
mod message;
mod outcome;
mod registry_task;
mod submission_data;

pub use item::{ItemOutcome, RegistryTaskItem, SubmissionItemData};
pub use kind::TaskType;
pub use message::TaskMessage;
pub use outcome::TaskOutcome;
pub use registry_task::RegistryTask;
pub use submission_data::{ProcessingInfo, SubmissionTaskData};
