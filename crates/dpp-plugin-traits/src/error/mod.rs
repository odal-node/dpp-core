//! What goes wrong: a call that failed ([`PluginError`], with its field-level
//! detail [`PluginFieldError`]), and a plugin a host does not run
//! ([`PluginRefusal`]).

mod plugin_error;
mod plugin_refusal;
#[cfg(test)]
mod tests;

pub use plugin_error::*;
pub use plugin_refusal::*;
