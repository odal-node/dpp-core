//! Why a `did:webvh` DID or its log is refused.

use crate::did_builder::DidWebUrlError;

/// Why a DID is not a `did:webvh`, or a log is not that DID's.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DidWebvhError {
    /// The text does not begin with `did:webvh:` and a code of 46 base58btc characters.
    #[error("not a did:webvh DID: it must be `did:webvh:`, a 46-character code and an address")]
    NotDidWebvh,
    /// The address after the code is not one the method allows. The rules are those of a
    /// `did:web` DID, but for an escape in the path, and the host needs at least two labels.
    #[error("the address in the DID is refused: {0}")]
    Address(#[from] DidWebUrlError),
    /// A part of the path has a `%` that is no escape, or its escapes stand for something that
    /// is not UTF-8 text, for a `/`, a `\` or a zero byte, or for a space at either end.
    #[error("a part of the address's path has an escape it may not have")]
    PathEscape,
    /// The log has no entry.
    #[error("the log is empty")]
    EmptyLog,
    /// An entry is refused, and with it the log.
    #[error("entry {number} of the log is refused: {reason}")]
    Entry {
        /// Which entry, counted from 1.
        number: usize,
        /// What is wrong with it.
        reason: LogEntryError,
    },
    /// The log is valid, and no entry of it is for the DID that was asked for.
    #[error("the log is of another DID")]
    OtherDid,
}

/// Why one entry of a log is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum LogEntryError {
    /// Not a JSON object with `versionId`, `versionTime`, `parameters`, `state` and
    /// `proof`, each of its type, and nothing else.
    #[error("it is not a log entry")]
    NotAnEntry,
    /// `versionId` does not carry the number after the entry before, or not the hash of
    /// this entry: the entry was edited, or one was left out, added or moved.
    #[error("its version does not follow from its content and the entry before")]
    VersionId,
    /// `versionTime` is not a UTC time, is not later than that of the entry before, or
    /// lies in the future.
    #[error("its time is not UTC, not later than the entry before, or in the future")]
    VersionTime,
    /// The named parameter is unknown, missing where it is required, not of its type, or
    /// not allowed in this entry.
    #[error("its parameter {0:?} is unknown, missing or not allowed here")]
    Parameter(String),
    /// The log uses witnesses, whose proofs are in a file that is not read here.
    #[error("it needs the proofs of witnesses, which are not supported")]
    Witnesses,
    /// The code in the DID is not the hash of the first entry.
    #[error("the code in the DID is not the hash of the first entry")]
    Scid,
    /// `updateKeys` holds a key the entry before did not announce in `nextKeyHashes`.
    #[error("it brings a key that the entry before did not announce")]
    UnannouncedKey,
    /// The signature is by a key that may not sign this entry.
    #[error("it is signed by a key that may not change this DID")]
    UnauthorizedKey,
    /// There is no proof, one is not of the form the method requires, or its signature
    /// does not verify.
    #[error("its proof is missing, malformed or does not verify")]
    Proof,
    /// The document's `id` is not a `did:webvh` DID with the code of this log.
    #[error("its document is of another DID")]
    DocumentId,
    /// The document has a new address, and the log does not allow a move or the document
    /// does not name the old address in `alsoKnownAs`.
    #[error("it moves the DID, which the log does not allow, or not in this way")]
    Move,
    /// The DID was deactivated by an earlier entry.
    #[error("it follows the entry that deactivated the DID")]
    AfterDeactivation,
}
