//! SD-JWT VC — a passport as a credential a holder can present in part.
//!
//! Implements **IETF RFC 9901** (Selective Disclosure for JSON Web Tokens,
//! Standards Track, November 2025) through [`dpp_crypto::sd_jwt`], and the
//! credential profile **draft-ietf-oauth-sd-jwt-vc-28** (30 November 2026), read
//! on 2026-12-04. The code was first written against revision 19, and the clauses
//! cited below were read again in revision 28.
//!
//! **No conformance is claimed for the profile.** It is an Internet-Draft, in the
//! RFC Editor's queue but not published as an RFC, and an Internet-Draft is
//! explicitly not reference material. What can honestly be said of it is the
//! sentence above: which document was read, and when. RFC 9901 is a different
//! matter. It is a published standard, and it is claimed separately, for
//! [`dpp_crypto::sd_jwt`] only and on the RFC's own examples; nothing in this
//! module is part of that claim.
//!
//! # What this is for
//!
//! The existing read path filters server-side: a caller presents a credential,
//! the node decides what that audience may see, and returns the remainder. That
//! works, and it puts the node in the trust path of every read.
//!
//! This is the other shape. The issuer signs once over salted digests and hands
//! the cleartext to the holder as disclosures. The holder forwards the signed
//! token plus whichever disclosures it chooses, and a third party verifies the
//! subset without the issuing node being reachable at all.
//!
//! It does not replace the audience-scoped read. Both exist: the endpoint for
//! callers who want the node to filter, the credential for holders who want to
//! prove things without it.
//!
//! # The property that is hard to get any other way
//!
//! A passport's signed views are frozen at publish, and publishing is a one-way
//! transition. So a field reclassified from public to restricted *after* publish
//! cannot be withdrawn from a passport already issued — its cleartext is inside
//! a signature that cannot be remade. Under selective disclosure, withdrawal is
//! free: stop releasing that disclosure and the signature still verifies.
//!
//! That is why [`issue`] conceals **every non-public claim** rather than only
//! the ones some audience is currently denied. A claim issued in cleartext can
//! never be withdrawn, so anything whose classification could move must be
//! disclosable from the start.
//!
//! The limit, stated plainly: this constrains a party that has not already been
//! given the disclosure. A holder who has it can still reveal it.
//!
//! # Where the passport sits
//!
//! Under one claim, [`PASSPORT_CLAIM`]. The root of the credential holds what
//! [`issue`] sets (`iss`, `vct`, `iat`, `exp`, and `nbf`, `cnf` and `status` when
//! they are given) and nothing of the passport's.
//!
//! The alternative was to merge the passport's root members into the credential's
//! claims. That leaves the credential's claim names to the passport schema, and
//! the profile registers names of its own (clause 2.2.2). One of them collided: a
//! passport has a lifecycle `status` (`draft`, `published`, and so on), and at the
//! root of a credential `status` is the reference to a Token Status List, which a
//! Verifier is told to check (clause 2.4). Every credential issued that way
//! carried `"status": "draft"` in the clear, and `exp` or `nbf` in a passport
//! would have become the credential's own validity window.
//!
//! Nested, a passport member cannot be read as a claim of the credential, whatever
//! a later schema adds. The price is that a path into the passport has one more
//! segment, and that a reader expecting application claims at the root finds one
//! object claim instead. The profile's examples put them at the root; it does not
//! require it.
//!
//! So a [`ClaimPath`](dpp_crypto::sd_jwt::ClaimPath) that chooses what a Holder
//! presents starts at [`PASSPORT_CLAIM`]: `["passport", "productGroupData",
//! "cathodeMaterial"]`. A path written from the passport alone names nothing in the
//! credential, and choosing by it is refused (`SdJwtError::ClaimNotInToken`).
//!
//! The passport's own `status` is a snapshot, like every other member of it: the
//! credential cannot follow a passport that is later suspended or retired.
//!
//! # Key Binding
//!
//! Without it, anyone who holds a copy of a credential can present it as their
//! own (RFC 9901 clause 9.5). With it, a presentation carries a Key Binding JWT
//! signed by a key the credential names, for one Verifier and one challenge
//! (clause 4.3). The mechanism is `dpp_crypto::sd_jwt`'s. This module decides
//! where it applies:
//!
//! - [`issue`] names the Holder's key when [`Issuance::holder_key`] is
//!   set, as `cnf` with RFC 7800's `jwk` method, signed in the clear.
//! - A Holder binds a presentation with
//!   [`SdJwt::present_with_key_binding`](dpp_crypto::sd_jwt::SdJwt::present_with_key_binding).
//! - [`verify`] takes the caller's policy: a
//!   [`KeyBindingPolicy`](dpp_crypto::sd_jwt::KeyBindingPolicy) requires a Key
//!   Binding JWT, and `None` refuses one, since a Verifier that expects an SD-JWT
//!   MUST find the last segment empty (clause 4).
//!
//! What the profile adds to RFC 9901 for `cnf`, read in draft-28:
//!
//! - **Clause 2.2.2.3:** `cnf` is OPTIONAL unless Key Binding is to be supported,
//!   and then REQUIRED; a JWK (RFC 7800 clause 3.2) is RECOMMENDED; and `cnf`, with
//!   its sub-claims, MUST NOT be included in Disclosures. RFC 9901 clause 9.7 only
//!   tells an Issuer not to make it selectively disclosable, and tells a Verifier to
//!   expect that it might be. Under the profile, [`verify`] refuses a credential
//!   whose `cnf`, or any other claim the clause lists, arrived in a Disclosure.
//! - **Clause 2.2.2.3.1:** RFC 7800 clause 3 asks a JWT that has `cnf` to carry
//!   `sub` or `iss` as well. The draft sets that aside and updates RFC 7800, so a
//!   `cnf` may stand without either. Nothing here depends on it: [`issue`] always
//!   writes `iss`, and [`verify`] requires one.
//! - **Clause 2.4:** when Key Binding is required, the Key Binding JWT is verified
//!   as RFC 9901 clause 7.3 says, with the key in `cnf`.
//! - **Clause 8.3:** a confirmation method that fetches key material (`x5u`, `jku`,
//!   a URL in `kid`) is not to be resolved. Only `jwk` with an Ed25519, P-256,
//!   P-384 or P-521 key is read here, so nothing is fetched.
//!
//! # Where this crate differs from the draft
//!
//! - **`iss` is required.** Clause 2.2.2.3 makes `iss` OPTIONAL, for a credential
//!   whose issuer is conveyed another way, such as the subject of the end-entity
//!   certificate of an `x5c` header (clause 2.5). [`verify`] refuses a credential
//!   whose `iss` is absent or is not a string, so a credential of that kind is
//!   refused here.
//! - **No key discovery.** Clauses 2.4 and 2.5 have the recipient find and validate
//!   the issuer's key by a mechanism its policy permits, and say that policy, not
//!   the credential, chooses between `iss` and `x5c` when both are present.
//!   [`verify`] takes the key as an argument and does none of that. It does not
//!   read an `x5c` header, and it does not check `iss` against the key's
//!   certificate or against the issuer metadata (clause 4.3); the caller does.
//! - **`vct` is matched exactly.** Clause 2.2.2.2 has a Holder or Verifier treat a
//!   credential as being of a type if the type is its `vct` or one of its
//!   `aka_vcts`. [`verify`] compares `vct` alone, so a credential whose `aka_vcts`
//!   lists the expected type under a different `vct` is refused. It keeps `aka_vcts`
//!   out of Disclosures and does not check its shape. [`issue`] never writes it.
//! - **`iss` is not checked as a URL.** Clause 4 asks for an HTTPS URL with no query
//!   or fragment, and, in revision 28 but not in revision 19, a path with no
//!   dot-segments. [`issue`] writes the string it is given, and
//!   [`build_issuer_metadata`] does the same.
//!
//! # What is deliberately absent
//!
//! - **`x5c` issuance.** Clause 2.5's other key-discovery mechanism makes the
//!   issuer the subject of an end-entity certificate. See
//!   [`build_issuer_metadata`] for why that is not this
//!   module's decision to make.
//! - **Type Metadata.** Clause 5 lets a `vct` publish per-claim `sd` and
//!   `mandatory` rules that a verifier then enforces (clause 5.7, which clause 2.4
//!   makes optional for a recipient). That maps closely onto the
//!   per-property disclosure classes the schemas already carry, and is worth
//!   doing — but it is a second artefact to publish and version, and it is not
//!   needed for a credential to verify.
//! - **Replacing the per-audience signatures.** Those stay. Cutting them over is
//!   a wire change to every passport, and nothing outside this repository
//!   consumes an SD-JWT VC yet.
//!
//! # Withdrawing a credential
//!
//! A credential has to be able to end, and [`issue`] refuses one that cannot: it
//! needs an `exp`, a status reference, or both, or it fails with
//! [`SdJwtVcError::Unbounded`]. The profile makes each optional (clause 2.2.2), and a
//! credential with neither verifies until its key is revoked, whatever happens to the
//! passport it was issued from. OpenID4VC HAIP 1.0 clause 6.1 asks an Issuer that
//! limits validity to use one or both; here the limit is not the Issuer's to skip,
//! though its length is.
//!
//! **It ends.** [`Issuance::expires_at`], when given, is written as `exp`. It is the
//! longest a Verifier that never asks about status can be misled by a credential the
//! Issuer has since withdrawn, so it should be as short as the passport's use allows,
//! and the passport has to stay available after its operator has ceased (ESPR Art.
//! 11(e)), which a credential that has expired cannot be issued again to serve.
//! [`Issuance::not_before`] is written as `nbf` when given. Both sit at the root and
//! are never concealed (RFC 9901 clause 9.7), so a Holder cannot leave either out of
//! a presentation, and [`verify`] enforces them.
//!
//! **It is withdrawn early.** The profile's clause 2.2.2.3 registers an OPTIONAL
//! `status` claim, *"the information on how to read the status of the Verifiable
//! Digital Credential"*, by reference to the IETF Token Status List draft, and clause 2.4
//! says a verifier SHOULD check it when present. [`issue`] writes that claim when
//! [`Issuance::status`] names a
//! [`StatusReference`](crate::token_status_list::StatusReference): an index into a
//! list the status issuer publishes. [`verify`] holds the claim to its shape
//! (draft-ietf-oauth-status-list-21 section 6.2) and returns it, and the check
//! itself, which needs the list and so a fetch, is
//! [`token_status_list`](crate::token_status_list). A credential issued with an
//! `exp` and no reference cannot be withdrawn before it: suspending, retiring or
//! superseding the passport it was issued from changes nothing about it until then.
//!
//! The list is not published here. The status issuer needs somewhere to host it,
//! and until it does, a reference points at nothing a verifier can fetch.

pub mod error;
mod issue;
pub mod issuer_metadata;
mod vct;
mod verify;

#[cfg(test)]
mod tests;

pub use error::SdJwtVcError;
pub use issue::{Issuance, issue};
pub use issuer_metadata::{WELL_KNOWN_PATH, build_issuer_metadata};
pub use vct::vct_for;
pub use verify::verify;

/// The media type of the Issuer-signed JWT, draft-28 clause 2.2.1.
///
/// `dc+sd-jwt`, not `vc+sd-jwt`: the transitional allowance for the older value
/// was **removed** in -19 and is still absent from -28, so emitting it would now be
/// wrong rather than merely dated.
pub const TYP: &str = "dc+sd-jwt";

/// The claim a credential holds its passport under, and the only place a
/// passport's members appear. See "Where the passport sits" in the module docs.
pub const PASSPORT_CLAIM: &str = "passport";
