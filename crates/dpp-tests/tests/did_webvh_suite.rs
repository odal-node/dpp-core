//! The did:webvh method's own test suite, all of it.
//!
//! `dpp-vc` holds one log of each sound scenario among its fixtures. The suite has more:
//! the same scenarios as five other programs write them, logs with a mistake that must be
//! refused, and DIDs with the address each stands for. This reads a checkout of it:
//!
//! ```text
//! DIDWEBVH_TEST_SUITE=target/didwebvh-test-suite \
//!     cargo test -p dpp-tests --test did_webvh_suite -- --ignored
//! ```
//!
//! `.github/workflows/did-webvh-suite.yml` pins the commit and runs it. A scenario that
//! the suite adds has to be run or listed here before the pin can move.
//!
//! The suite is <https://github.com/decentralized-identity/didwebvh-test-suite>, Apache
//! License 2.0. Nothing of it is copied here.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use dpp_vc::{DidWebvhError, DidWebvhHistory, LogEntryError, did_webvh_log_url};
use serde_json::Value;

/// The probes that are refused here on purpose. The suite requires no outcome of a probe.
/// This one writes a host name in another script with escapes, where the name's `xn--`
/// form is the only one taken.
const PROBES_REFUSED: [&str; 1] = ["idn-pct-ulabel-probe"];

/// The logs whose numbered results are not of the version they are numbered after. The
/// suite's README says that `resolutionResult.<n>.json` is the result at version `n`, and
/// that each file is the raw output of the program. This one gives the last version in each.
const NUMBERED_RESULTS_OF_THE_LAST: [&str; 1] = ["multi-update/python"];

/// What each log with a mistake is refused for. Where the first and the last entry name
/// different DIDs, the log is read as that of each, and has a refusal for each.
///
/// `negative-scid-mismatch-genesis` and the second DID of `negative-portable-scid-swap`
/// have a code that no hash can be, so the DID is refused before its log is read.
fn refusals() -> BTreeMap<&'static str, Vec<DidWebvhError>> {
    let entry = |number, reason| vec![DidWebvhError::Entry { number, reason }];
    let parameter = |name: &str| LogEntryError::Parameter(name.to_owned());
    BTreeMap::from([
        (
            "negative-cross-did-witness-replay",
            entry(2, LogEntryError::Unwitnessed),
        ),
        (
            "negative-did-key-body-fragment-mismatch",
            entry(1, LogEntryError::Proof),
        ),
        (
            "negative-duplicate-witness-ids",
            entry(1, parameter("witness")),
        ),
        (
            "negative-portable-scid-swap",
            [
                entry(2, LogEntryError::DocumentId),
                vec![DidWebvhError::NotDidWebvh],
            ]
            .concat(),
        ),
        (
            "negative-pre-rotation-omit-updatekeys",
            entry(2, parameter("updateKeys")),
        ),
        (
            "negative-scid-mismatch-genesis",
            vec![DidWebvhError::NotDidWebvh],
        ),
        (
            "negative-unknown-method-version",
            entry(1, parameter("method")),
        ),
        (
            "negative-versiontime-future",
            entry(2, LogEntryError::VersionTime),
        ),
        (
            "negative-versiontime-non-monotonic",
            entry(2, LogEntryError::VersionTime),
        ),
        (
            "negative-witness-update-threshold-not-met",
            entry(2, LogEntryError::Unwitnessed),
        ),
        ("negative-wrong-cryptosuite", entry(1, LogEntryError::Proof)),
        (
            "negative-zero-witness-threshold",
            entry(1, parameter("witness")),
        ),
    ])
}

/// One scenario of the suite.
struct Scenario {
    name: String,
    folder: PathBuf,
    script: String,
}

impl Scenario {
    /// Whether the script has this line at its top level.
    fn says(&self, line: &str) -> bool {
        self.script.lines().any(|own| own == line)
    }

    /// Each program that wrote a log for this scenario: its name, its folder and the log.
    /// Where a scenario is about an address only, some programs leave an empty file.
    fn logs(&self) -> Vec<(String, PathBuf, String)> {
        folders(&self.folder)
            .into_iter()
            .map(|(program, folder)| {
                let log = read(&folder.join("did.jsonl"));
                (format!("{}/{program}", self.name), folder, log)
            })
            .filter(|(_, _, log)| !log.trim().is_empty())
            .collect()
    }

    /// The DIDs whose address the script asks for, with the address, or `None` where the
    /// DID must be refused.
    fn addresses(&self) -> Vec<(String, Option<String>)> {
        let mut asked = Vec::new();
        let mut did = None;
        for line in self.script.lines().map(str::trim) {
            if let Some(value) = line.strip_prefix("did: ") {
                did = Some(value.trim_matches('"').to_owned());
            } else if let Some(url) = line.strip_prefix("expectFetchUrl: ") {
                let did = did.take().expect("a DID before its address");
                asked.push((did, Some(url.trim_matches('"').to_owned())));
            } else if line.starts_with("expectError: ")
                && let Some(did) = did.take()
            {
                asked.push((did, None));
            }
        }
        let steps = self.script.matches("op: resolve-did").count();
        assert_eq!(asked.len(), steps, "{}: a step was not read", self.name);
        asked
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The folders in `folder`, by name.
fn folders(folder: &Path) -> BTreeMap<String, PathBuf> {
    fs::read_dir(folder)
        .unwrap_or_else(|e| panic!("read {}: {e}", folder.display()))
        .map(|entry| entry.expect("a folder entry").path())
        .filter(|path| path.is_dir())
        .map(|path| {
            let name = path.file_name().expect("a name").to_str().expect("UTF-8");
            (name.to_owned(), path.clone())
        })
        .collect()
}

fn suite() -> Vec<Scenario> {
    let given = std::env::var_os("DIDWEBVH_TEST_SUITE")
        .expect("DIDWEBVH_TEST_SUITE names a checkout of the suite");
    // Cargo runs a test in its crate's folder, and the variable is relative to the root.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(given);
    folders(&root.join("vectors"))
        .into_iter()
        .map(|(name, folder)| Scenario {
            script: read(&folder.join("script.yaml")),
            name,
            folder,
        })
        .collect()
}

/// Read `log`, with the proofs of its witnesses where `folder` has them.
fn history(did: &str, log: &str, folder: &Path) -> Result<DidWebvhHistory, DidWebvhError> {
    let proofs = folder.join("did-witness.json");
    if proofs.is_file() {
        DidWebvhHistory::read_witnessed(did, log, &read(&proofs), chrono::Utc::now())
    } else {
        DidWebvhHistory::read(did, log, chrono::Utc::now())
    }
}

/// The DID the document of a log's line names.
fn did_in(line: &str) -> String {
    let entry: Value = serde_json::from_str(line).expect("a log entry is JSON");
    entry["state"]["id"]
        .as_str()
        .expect("the document's id")
        .to_owned()
}

/// A document without its services. A resolver adds two that every did:webvh DID has,
/// `#files` and `#whois`. The suite's documents have them, and a log does not.
fn without_services(document: &Value) -> Value {
    let mut document = document.clone();
    document
        .as_object_mut()
        .expect("a document")
        .remove("service");
    document
}

/// Every sound log reads as the suite says: the same last version with the same document,
/// and the same for each earlier version that the suite asks for by its number.
#[test]
#[ignore = "reads the suite from the folder DIDWEBVH_TEST_SUITE names"]
fn every_sound_log_reads_as_the_suite_says() {
    let (mut read_logs, mut with_witnesses) = (0, 0);
    for scenario in suite() {
        if scenario.says("negative: true") {
            continue;
        }
        for (name, folder, log) in scenario.logs() {
            let did = did_in(log.lines().last().expect("an entry"));
            if folder.join("did-witness.json").is_file() {
                // Without their proofs it is refused, and the refusal says what is missing.
                let without = DidWebvhHistory::read(&did, &log, chrono::Utc::now());
                let reason = LogEntryError::Witnesses;
                let refusal = DidWebvhError::Entry { number: 1, reason };
                assert_eq!(without.err(), Some(refusal), "{name}");
                with_witnesses += 1;
            }
            let history =
                history(&did, &log, &folder).unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
            let versions = history.versions();
            let mut expected = vec![("resolutionResult.json".to_owned(), versions.len())];
            for number in 1..=versions.len() {
                let file = format!("resolutionResult.{number}.json");
                if folder.join(&file).is_file() {
                    let of_the_last = NUMBERED_RESULTS_OF_THE_LAST.contains(&name.as_str());
                    expected.push((file, if of_the_last { versions.len() } else { number }));
                }
            }
            for (file, number) in expected {
                let result: Value = serde_json::from_str(&read(&folder.join(&file))).expect("JSON");
                let version = &versions[number - 1];
                let metadata = &result["didDocumentMetadata"];
                assert_eq!(metadata["versionId"], *version.version_id, "{name}: {file}");
                let document = &result["didDocument"];
                // The suite gives none for a DID that was deactivated.
                if document.is_null() {
                    assert_eq!(metadata["deactivated"], true, "{name}: {file}");
                } else {
                    let ours = without_services(&version.document);
                    assert_eq!(without_services(document), ours, "{name}: {file}");
                }
            }
            read_logs += 1;
        }
    }
    assert_eq!((read_logs, with_witnesses), (82, 12));
}

/// Every log with a mistake in it is refused, for the reason that is written down here.
#[test]
#[ignore = "reads the suite from the folder DIDWEBVH_TEST_SUITE names"]
fn every_log_with_a_mistake_is_refused_for_a_known_reason() {
    let expected = refusals();
    let mut found = BTreeSet::new();
    for scenario in suite() {
        if !scenario.says("negative: true") {
            continue;
        }
        for (name, folder, log) in scenario.logs() {
            let mut dids = vec![
                did_in(log.lines().next().expect("an entry")),
                did_in(log.lines().last().expect("an entry")),
            ];
            dids.dedup();
            let refused: Vec<_> = dids
                .iter()
                .map(|did| {
                    history(did, &log, &folder)
                        .err()
                        .unwrap_or_else(|| panic!("{name}: a log with a mistake was accepted"))
                })
                .collect();
            let reasons = expected
                .get(scenario.name.as_str())
                .unwrap_or_else(|| panic!("{name}: is new, and refused for {refused:?}"));
            assert_eq!(&refused, reasons, "{name}");
            found.insert(scenario.name.clone());
        }
    }
    let listed: BTreeSet<_> = expected.keys().map(|name| (*name).to_owned()).collect();
    assert_eq!(
        found, listed,
        "the scenarios of the suite, and the ones listed here"
    );
}

/// Every DID gives the address the suite says, or is refused where the suite says so.
#[test]
#[ignore = "reads the suite from the folder DIDWEBVH_TEST_SUITE names"]
fn every_did_gives_the_address_the_suite_says() {
    let (mut given, mut refused, mut probes_refused) = (0, 0, 0);
    for scenario in suite() {
        for (did, expected) in scenario.addresses() {
            let ours = did_webvh_log_url(&did);
            if PROBES_REFUSED.contains(&scenario.name.as_str()) {
                assert!(
                    scenario.says("probe: true"),
                    "{}: is no probe now",
                    scenario.name
                );
                assert!(
                    matches!(ours, Err(DidWebvhError::Address(_))),
                    "{did}: {ours:?}"
                );
                probes_refused += 1;
            } else if let Some(url) = expected {
                assert_eq!(ours, Ok(url), "{did}");
                given += 1;
            } else {
                // Not `NotDidWebvh`: the code in these is sound, and the address is not.
                let for_the_address = matches!(
                    ours,
                    Err(DidWebvhError::Address(_) | DidWebvhError::PathEscape)
                );
                assert!(for_the_address, "{did}: {ours:?}");
                refused += 1;
            }
        }
    }
    assert_eq!((given, refused, probes_refused), (8, 12, 4));
}

/// Each scenario of the suite holds a log or asks for an address, so the tests above
/// leave none out.
#[test]
#[ignore = "reads the suite from the folder DIDWEBVH_TEST_SUITE names"]
fn no_scenario_is_left_out() {
    let left_out: Vec<_> = suite()
        .iter()
        .filter(|scenario| scenario.logs().is_empty() && scenario.addresses().is_empty())
        .map(|scenario| scenario.name.clone())
        .collect();
    assert!(left_out.is_empty(), "nothing here runs {left_out:?}");
}
