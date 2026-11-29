//! The I/O boundary for JAdES signature time-stamping.

mod archive_authority;
mod authority;
mod error;

pub use archive_authority::ArchiveTimestampAuthority;
pub use authority::TimestampAuthority;
pub use error::{JadesArchiveTimestampError, JadesTimestampError};
