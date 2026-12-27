//! Why a `did:webvh` DID or its log is refused.

// LAYOUT-DEVIATION(rule 1): rule 14 has every error of this module in this file, and
// reading a log, reading one entry and writing one fail in three different ways.

use dpp_crypto::keystore::SignError;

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
    /// The file with the proofs of the witnesses is not a JSON array.
    #[error("the witness file is not a list of proofs")]
    WitnessFile,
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
    /// Witnesses have to approve it, and the file with their proofs was not given. Nothing
    /// else is wrong with the log.
    #[error("it needs the proofs of its witnesses, and none were given")]
    Witnesses,
    /// Fewer witnesses approved it, or an entry after it, than the log asks for.
    #[error("too few of its witnesses approved it")]
    Unwitnessed,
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

/// Why a log was not written. The log is as it was before.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DidWebvhWriteError {
    /// A change key is not an Ed25519 key, the only kind the method signs with. The keys
    /// that sign passports may be of any kind.
    #[error("a key that signs or is announced for changes must be an Ed25519 key")]
    NotEd25519,
    /// No key is announced for the next change, so there could never be one.
    #[error("announce at least one key for the next change")]
    NoNextKey,
    /// A key has two uses. One for changes is or was one for passports, one for passports was
    /// one for changes or is announced as one, or one announced for the next change has
    /// signed a change already. Whoever stole that key from the machine that signs could
    /// then take over the DID, which announcing keys is there to prevent.
    #[error("a key for changes must be a new one, and none may ever sign passports")]
    KeyInUse,
    /// The key backend signs with a key that an earlier entry withdrew, as one restored from
    /// an old copy does. Revoke it there.
    #[error("the key backend signs with a key that was withdrawn")]
    KeyWithdrawn,
    /// The key to withdraw is not listed, or the key backend signs with it. Revoke it there
    /// instead, which gives the backend a new one.
    #[error("the key to withdraw is not listed, or has to be revoked in the key backend")]
    CannotWithdraw,
    /// The DID is at that address already.
    #[error("the DID is already at that address")]
    SameAddress,
    /// The log has an entry that this library would not have written. It can be read, and it
    /// is changed with the program that made it.
    #[error("the log was written by another program, and can only be read here")]
    AnotherProgram,
    /// The keys for the document could not be read from the key backend.
    #[error("the keys for the document: {0}")]
    DocumentKeys(String),
    /// The change key could not sign.
    #[error(transparent)]
    Sign(#[from] SignError),
    /// The entry breaks a rule of the method, by the same check that reads a log. Among
    /// them: a key signs that was not announced, or the last entry is not older than now.
    #[error("the new entry would be refused: {0}")]
    Refused(#[from] DidWebvhError),
}
