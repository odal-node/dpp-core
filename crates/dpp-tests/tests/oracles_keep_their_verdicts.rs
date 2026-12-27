//! Drift tripwire: every workflow that runs a conformance oracle keeps what the judge said
//! about each document, and holds it to the corpus first.
//!
//! An oracle that keeps only its log leaves nothing behind once GitHub deletes that, and one
//! that judges half of its corpus is as green as one that judges all of it.
//! `scripts/oracle-verdicts.sh` refuses the second. This sees to it that each oracle asks.

use std::fs;
use std::path::Path;

/// How many oracles there were when this was written. Fewer means that they moved, and that
/// this looks in the wrong place.
const AT_LEAST: usize = 10;

/// The steps of a workflow, each from its `- name:` or `- uses:` to the next.
fn steps(workflow: &str) -> Vec<&str> {
    workflow.split("\n      - ").skip(1).collect()
}

/// What an oracle's workflow lacks, or nothing.
fn missing(workflow: &str) -> Option<&'static str> {
    let steps = steps(workflow);
    let also_after_a_failure = |step: &&str| step.contains("if: ${{ !cancelled() }}");
    let checks = |step: &str| step.contains("bash scripts/oracle-verdicts.sh ");
    let keeps = |step: &str| {
        step.contains("uses: actions/upload-artifact@") && step.contains("target/oracle-verdicts")
    };
    let Some(checked) = steps.iter().position(|step| checks(step)) else {
        return Some("does not hold its verdicts to the corpus with scripts/oracle-verdicts.sh");
    };
    let Some(kept) = steps.iter().position(|step| keeps(step)) else {
        return Some("does not upload target/oracle-verdicts");
    };
    if kept < checked {
        return Some("uploads its verdicts before they name the commit and the corpus");
    }
    let both = [steps[checked], steps[kept]];
    (!both.iter().all(also_after_a_failure))
        .then_some("keeps its verdicts only when the run passed: use `if: ${{ !cancelled() }}`")
}

#[test]
fn every_oracle_checks_and_keeps_its_verdicts() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    let mut oracles = 0;
    let mut wrong = Vec::new();
    for entry in fs::read_dir(&folder).expect("the workflows") {
        let path = entry.expect("a folder entry").path();
        let name = path.file_name().expect("a name").to_string_lossy();
        if !name.ends_with("-oracle.yml") {
            continue;
        }
        oracles += 1;
        let workflow = fs::read_to_string(&path).expect("a workflow is text");
        if let Some(lack) = missing(&workflow) {
            wrong.push(format!("{name} {lack}"));
        }
    }
    assert!(oracles >= AT_LEAST, "only {oracles} oracle workflows found");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_workflow_that_keeps_nothing_is_reported() {
    let check = "\n      - name: Check\n        if: ${{ !cancelled() }}\n        run: bash scripts/oracle-verdicts.sh a 1 b\n";
    let keep = "\n      - name: Keep\n        if: ${{ !cancelled() }}\n        uses: actions/upload-artifact@0\n        with:\n          path: target/oracle-verdicts\n";
    assert_eq!(missing(&[check, keep].concat()), None);
    let on_failure = keep.replace("!cancelled()", "failure()");
    for workflow in [
        String::new(),
        check.to_owned(),
        keep.to_owned(),
        [keep, check].concat(),
        [check, &on_failure].concat(),
        [check, &keep.replace("oracle-verdicts", "jose-oracle")].concat(),
    ] {
        assert!(missing(&workflow).is_some(), "{workflow}");
    }
}
