//! What a host tells a plugin beside the product data.

/// What the host knows about a product that its data does not state.
///
/// It reaches a plugin beside the data and never inside it, so the data a plugin is
/// given is the data a passport holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginContext {
    /// The date whose law governs the product, `YYYY-MM-DD`: the day it was placed
    /// on the market. `None` when the host does not know it.
    ///
    /// A plugin built with `dpp-plugin-sdk` only ever sees text of that form.
    /// Never stand in today's date for a missing one: a product is judged by the
    /// law in force when it was placed on the market, so an answer made against
    /// today would change as phase dates pass.
    pub law_in_force_on: Option<String>,
    /// The version of the product group's schema the data is written in.
    pub schema_version: Option<String>,
    /// Whether a binding passport obligation is in force for the product group.
    pub obligation_in_force: bool,
}
