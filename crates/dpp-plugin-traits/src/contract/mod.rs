//! The contract as an interface file ([`WIT`]), its version ([`ContractVersion`]),
//! and what a host asks of a plugin before it runs any of its code
//! ([`check_contract`]).

mod check;
#[cfg(test)]
mod tests;
mod version;

pub use check::*;
pub use version::*;
