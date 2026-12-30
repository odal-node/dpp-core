//! JAdES baseline signatures — ETSI TS 119 182-1 V1.2.1 (2024-07).
//!
//! JAdES is an AdES signature format built directly on JWS (IETF RFC 7515), and
//! its scope covers **qualified electronic seals** as defined in Regulation (EU)
//! No 910/2014. That is the fact this module exists to exploit: a qualified seal
//! does not have to be a document-format container over bytes. It can be a JWS.
//!
//! # Why this is here rather than in an adapter
//!
//! A remote signing provider signs bytes. Everything else about a JAdES
//! signature — which header parameters are present, how the signing input is
//! derived, how JWS serialization is assembled — is format work, and format
//! work is a primitive.
//!
//! Splitting it this way is what makes the sealing provider replaceable. An
//! adapter that asked its provider to *produce* a JAdES would only work with
//! providers that sell JAdES; one that asks for a raw signature over a
//! caller-supplied digest works with essentially all of them, because
//! signing a hash is the one operation every provider offers. So the format
//! stays here, the network stays with the caller, and which provider signs is a
//! deployment question.
//!
//! # What this module does not claim
//!
//! **It does not make a signature qualified.** Qualified status comes from the
//! certificate, the creation device and the trust service provider behind them —
//! Art. 3(27) of Regulation (EU) No 910/2014 makes it a three-part conjunction,
//! and none of the three is a property of the bytes assembled here. This module
//! produces structurally conformant JAdES baseline signatures. What a signature
//! is worth depends on the certificates, evidence, and trust service behind it.
//!
//! It also does not validate. Validation is ETSI EN 319 102-1 and needs trust
//! anchors, certificate paths and revocation data — a different and much larger
//! object. See [`crate::jws::verifier`] for the compact and flattened plain-JWS
//! signature check, which is a far smaller claim.
//!
//! # Scope: B-B, B-T, B-LT and B-LTA, attached payload
//!
//! Baseline B-B, B-T, B-LT and B-LTA signatures with an attached payload are
//! supported:
//!
//! - **B-B** is the signature alone and remains available as compact JWS.
//! - **B-T** adds an RFC 3161 signature time-stamp through the
//!   [`TimestampAuthority`] port and uses flattened JWS JSON Serialization for
//!   ETSI's `etsiU` unprotected header.
//! - **B-LT** adds caller-supplied certificate and revocation material as
//!   `xVals`, `rVals` and `tstVD`. [`JadesLongTermEvidence`] assembles the
//!   values but does not fetch, select, or validate them.
//! - **B-LTA** adds an RFC 3161 archive time-stamp through the
//!   [`ArchiveTimestampAuthority`] port. Its imprint uses either RFC 8785 JCS
//!   over clear-JSON `etsiU` components or Base64url-encoded components, and
//!   renewal preserves prior components while appending new validation data and
//!   a later archive time-stamp.
//! - A signature is taken from B-T to B-LTA over days, and the stage it has
//!   reached lives in memory. [`JadesSignature::restore`] reads a serialized B-T,
//!   B-LT or B-LTA back so the next stage can be added after a restart, checking
//!   the structure Table 1 sets out and nothing else.
//! - [`JadesUnprotectedHeader`] remains the ordered lower-level representation
//!   for other ETSI unsigned components.
//! - **Attached** means the payload travels inside the JWS. Detached payloads
//!   use the `sigD` header parameter (TS 119 182-1 clause 5.2.8), which then
//!   forces `crit` to be present. Keeping the payload attached avoids both, and
//!   the result is a signature a plain RFC 7515 library can still parse — see
//!   [`header`] for why the specification now goes out of its way to allow that.
//!
//! # Reading order
//!
//! - [`header`] — the protected header, and which parameters the standard
//!   actually requires.
//! - [`builder`] — the two-phase construction a remote signer needs.
//! - [`validation`] — caller-provided validation material for B-LT and B-LTA.

pub mod builder;
mod error;
pub mod header;
mod restore;
pub mod timestamp;
pub mod validation;

pub use builder::{JadesSignature, PreparedJades, prepare};
pub use error::{JadesAssemblyError, JadesRestoreError, JadesValidationError};
pub use header::{CertificateRef, EtsiUEncoding, JadesError, JadesHeader, JadesUnprotectedHeader};
pub use timestamp::{
    ArchiveTimestampAuthority, JadesArchiveTimestampError, JadesTimestampError, TimestampAuthority,
};
pub use validation::{JadesLongTermEvidence, JadesValidationValues};

#[cfg(test)]
mod tests;
