//! [`SubmissionOutcome`] — what became of a submitted request.

use serde::{Deserialize, Serialize};

/// What the registry reports about a submitted registration request.
///
/// 👁️ Observed vocabulary, User Guide v1.02 chapter 6.2.2: requests awaiting
/// validation are listed as `PROCESSING`, and completed ones as `SUCCESS` or
/// `FAILURE`.
///
/// 👁️ **Two spellings on the wire**, read from the registry's web client on
/// 2026-10-14. A registration's dashboard task carried a `status` of
/// `PROCESSING`, `SUCCESS` or `FAILURE`, and its `resultPayload.outcomeResult`
/// said `SUCCEEDED` or `FAILED`; the interface showed the latter when it was
/// present and the former otherwise. Both read as the same outcome here, so
/// neither turns into [`Unrecognised`](Self::Unrecognised) — which is not
/// terminal, and would keep a finished submission polled. A value is written
/// in the `status` spelling.
///
/// 📄 **Published vocabulary**, the Commission's OpenAPI of 18 December 2026
/// (*DPP Activity Dashboard Service API*, 2.0.0). It names the two fields
/// differently from the web client: a task's `status` is `PENDING`,
/// `PROCESSING`, `COMPLETED` or `ERROR`, and a finished task's
/// `outcome.outcomeResult` is `SUCCEEDED` or `FAILED`. Every one of those
/// values reads as a named variant here, and the observed `SUCCESS` and
/// `FAILURE` are still read.
///
/// 🚨 **`COMPLETED` is not `SUCCESS`.** A task is `COMPLETED` when processing
/// finished, whatever the business result: the specification's own example is
/// a registration with `status: COMPLETED` and `outcomeResult: FAILED`, refused
/// for a non-compliant item. [`Completed`](Self::Completed) therefore ends
/// polling and says nothing about whether any passport was registered; the
/// result is in `outcomeResult`. `ERROR` is likewise not a rejection of the
/// data but a technical failure of the task, so it is [`Error`](Self::Error)
/// and not [`Failure`](Self::Failure).
///
/// 🚨 **`outcomeResult` alone does not tell the two apart.** A task in `ERROR`
/// carries `outcomeResult: FAILED` too, so a caller that reads only the result
/// gets [`Failure`](Self::Failure) for a task that ruled on nothing. Read
/// `status` as well.
///
/// Deliberately **not** merged with
/// [`RegistryStatusCode`](crate::RegistryStatusCode) — see the module
/// documentation for why the two are different questions.
///
/// # A value this crate does not know is kept, not refused
///
/// The names come from what the registry's web interface shows and from the
/// published API schema, and either may grow or change. A reply carrying an
/// unknown value deserialises as [`Unrecognised`](Self::Unrecognised) with the
/// value intact. A parse error there would be indistinguishable from a
/// broken reply, and a caller holding a queued submission would have no way to
/// tell "the registry said something new" from "the registry said nothing".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
#[non_exhaustive]
pub enum SubmissionOutcome {
    /// Queued and not yet being processed (published `status` `PENDING`).
    /// **Not terminal.**
    Pending,
    /// Validation has not yet completed. **Not terminal.**
    Processing,
    /// Processing finished (published `status` `COMPLETED`).
    ///
    /// 🚨 **Terminal, and not a verdict.** The business result of a `COMPLETED`
    /// task is its `outcomeResult`, which can be `FAILED`; reading this as
    /// [`Success`](Self::Success) would record a registration that was refused.
    Completed,
    /// Processing failed (published `status` `ERROR`, with `outcomeResult`
    /// `FAILED`).
    ///
    /// Terminal. A failure of the task itself, such as a technical error, and
    /// not the registry ruling on the data, so unlike [`Failure`](Self::Failure)
    /// it says nothing about the passports submitted.
    Error,
    /// Every passport in the submission was accepted.
    Success,
    /// The submission was rejected. Read from an `outcomeResult`, it can also
    /// be a technical failure, see the type's documentation.
    ///
    /// 🚨 **All of it.** User Guide v1.02: *"When submitting multiple DPPs, if a
    /// single DPP has an error, all the DPPs in the same submission will be
    /// rejected."* There is no partial success, so a caller must not treat a
    /// failure as "some got through" and reconcile the difference.
    Failure,
    /// A value outside the six above, exactly as the registry sent it.
    ///
    /// **Not terminal.** Nothing says whether an unknown state is final, and
    /// reading it as `Failure` would discard a submission that may have
    /// succeeded, while reading it as `Success` would record a registration
    /// that may not exist. Polling on is the only reading that loses nothing.
    Unrecognised(String),
}

impl SubmissionOutcome {
    /// Whether the registry has finished with this submission.
    ///
    /// A caller polls while this is `false`. It exists so that "is it done?"
    /// has one answer rather than a `match` repeated at every call site, which
    /// is how a new variant becomes a silent fall-through.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        match self {
            Self::Pending | Self::Processing | Self::Unrecognised(_) => false,
            Self::Completed | Self::Error | Self::Success | Self::Failure => true,
        }
    }

    /// The wire value, spelled out rather than derived from `Serialize`.
    ///
    /// Renaming a variant must not silently change what is sent to or matched
    /// against a registry — the same reasoning that governs
    /// [`Granularity::wire_str`](crate::Granularity::wire_str).
    #[must_use]
    pub fn wire_str(&self) -> &str {
        match self {
            Self::Pending => "PENDING",
            Self::Processing => "PROCESSING",
            Self::Completed => "COMPLETED",
            Self::Error => "ERROR",
            Self::Success => "SUCCESS",
            Self::Failure => "FAILURE",
            Self::Unrecognised(value) => value,
        }
    }
}

impl From<String> for SubmissionOutcome {
    fn from(value: String) -> Self {
        match value.as_str() {
            "PENDING" => Self::Pending,
            "PROCESSING" => Self::Processing,
            "COMPLETED" => Self::Completed,
            "ERROR" => Self::Error,
            "SUCCESS" | "SUCCEEDED" => Self::Success,
            "FAILURE" | "FAILED" => Self::Failure,
            _ => Self::Unrecognised(value),
        }
    }
}

impl From<SubmissionOutcome> for String {
    fn from(outcome: SubmissionOutcome) -> Self {
        match outcome {
            SubmissionOutcome::Unrecognised(value) => value,
            known => known.wire_str().to_owned(),
        }
    }
}
