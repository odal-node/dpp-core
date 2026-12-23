//! What a host asks of a plugin before it runs any of the plugin's code.

use super::{CONTRACT_INTERFACE, ContractVersion};
use crate::error::PluginRefusal;

/// Decide from a component's import and export names whether a host may run it.
///
/// Both lists are part of the compiled file, so the answer needs nothing from the
/// plugin itself. Ask before instantiating it: a plugin that is asked for its
/// version after it has been started has already run.
///
/// Returns the version of the contract the plugin was built for. The names are the
/// ones the component states, such as `odal:plugin/product-group@2.0.0`.
///
/// # Errors
///
/// - [`PluginRefusal::Imports`] when the plugin asks its host for anything. A
///   plugin computes, and needs nothing to do it with.
/// - [`PluginRefusal::NoContract`] when it does not export the contract at all.
/// - [`PluginRefusal::UnreadableVersion`] when it does, under a name whose version
///   is not a semantic version.
/// - [`PluginRefusal::UnsupportedContract`] when it was built for a version this
///   crate does not describe.
pub fn check_contract<'a>(
    imports: impl IntoIterator<Item = &'a str>,
    exports: impl IntoIterator<Item = &'a str>,
) -> Result<ContractVersion, PluginRefusal> {
    let imports: Vec<String> = imports.into_iter().map(str::to_owned).collect();
    if !imports.is_empty() {
        return Err(PluginRefusal::Imports(imports));
    }

    // A plugin may carry the contract in two versions while hosts move from one to
    // the next, so one that is supported is enough.
    let mut refusal = PluginRefusal::NoContract;
    for name in exports {
        let Some(rest) = name.strip_prefix(CONTRACT_INTERFACE) else {
            continue;
        };
        let stated = match rest.strip_prefix('@') {
            Some(version) => version,
            None if rest.is_empty() => "",
            // Another interface whose name only begins the same way.
            None => continue,
        };
        match semver::Version::parse(stated) {
            Ok(v) => {
                let version = ContractVersion {
                    major: v.major,
                    minor: v.minor,
                };
                // A pre-release promises nothing about the release it precedes.
                if version.is_supported() && v.pre.is_empty() {
                    return Ok(version);
                }
                refusal = PluginRefusal::UnsupportedContract {
                    plugin: stated.to_owned(),
                    host: ContractVersion::CURRENT,
                };
            }
            Err(_) => refusal = PluginRefusal::UnreadableVersion(name.to_owned()),
        }
    }
    Err(refusal)
}
