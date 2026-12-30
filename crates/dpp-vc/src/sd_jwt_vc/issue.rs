//! Issuance — turning a passport payload into an SD-JWT VC.

use serde_json::{Map, Value};

use dpp_crypto::keystore::KeyBackend;
use dpp_crypto::sd_jwt::{Disclosure, SdJwt, build_payload, conceal_to, holder_key_confirmation};
use dpp_domain::Disclosure as DisclosureClass;
use dpp_domain::access::{DocumentScope, ProductGroupAccessPolicy, without_revealing_details};

use crate::token_status_list::StatusReference;

use super::error::SdJwtVcError;
use super::{PASSPORT_CLAIM, TYP};

/// The envelope key below which a product group's own schema governs.
///
/// The same boundary the access filter draws, and for the same reason: a
/// product group's classes apply to its payload and stop there, while envelope
/// classes apply everywhere.
const PRODUCT_GROUP_DATA: &str = "productGroupData";

/// What the Issuer says about the credential itself, as opposed to the passport it
/// carries: the claims [`issue`] sets at the root, beside the passport's
/// [`PASSPORT_CLAIM`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Issuance<'a> {
    /// `iss`. Being an HTTPS URI, it selects the JWT VC Issuer Metadata key
    /// discovery of clause 2.5.
    pub issuer: &'a str,
    /// `vct`, the type of the credential (clause 2.2.2.1).
    pub vct: &'a str,
    /// `iat`, in seconds since the epoch.
    pub issued_at: i64,
    /// `exp`, in seconds since the epoch: the instant at which the credential stops
    /// verifying (RFC 7519 clause 4.1.4). It has to be after [`Self::issued_at`].
    ///
    /// Optional, as the profile has it (clause 2.2.2), but a credential has to be
    /// able to end. With `None` there has to be a [`Self::status`] to end it by, and
    /// without one [`issue`] refuses with [`SdJwtVcError::Unbounded`]: a credential
    /// with neither verifies until its key is revoked, whatever happens to the
    /// passport it was issued from. OpenID4VC HAIP 1.0 clause 6.1 asks an Issuer that
    /// limits validity to use `exp`, a `status`, or both; here the limit is not the
    /// Issuer's to skip.
    ///
    /// With one, `exp` is the longest a Verifier that never looks at a status list can
    /// be misled by a credential the Issuer has since withdrawn, so it should be as
    /// short as the passport's use allows. A passport has to stay available after its
    /// operator has ceased (ESPR Art. 11(e)), and a credential that has expired cannot
    /// be issued again by one that has: how long to make it is the Issuer's to weigh.
    ///
    /// Written at the root and never concealed, since a Holder who could withhold it
    /// could turn an expired credential into an unbounded one (RFC 9901 clause 9.7).
    pub expires_at: Option<i64>,
    /// `nbf`, in seconds since the epoch: the instant before which the credential does
    /// not verify. `None` writes no `nbf`. With an [`Self::expires_at`] it has to be
    /// before it. Written at the root, and never concealed.
    pub not_before: Option<i64>,
    /// The Holder's public key (Ed25519, P-256, P-384 or P-521), to bind the credential to.
    ///
    /// Written as `cnf` with RFC 7800's `jwk` confirmation method, which clause
    /// 2.2.2.3 recommends, and which Key Binding requires: a presentation must then
    /// carry a Key Binding JWT signed by this key. `None` issues a credential that
    /// anyone holding a copy can present as their own (RFC 9901 clause 9.5).
    pub holder_key: Option<&'a dpp_crypto::jws::PublicKey>,
    /// Where the credential's status is kept, so that it can be withdrawn after it
    /// is issued.
    ///
    /// Written as `status`, with the `status_list` of draft-ietf-oauth-status-list-21
    /// section 6.2, which clause 2.2.2.3 of the profile registers the claim for and
    /// clause 2.4 tells a Verifier to check. It is never concealed. `None` issues a
    /// credential nobody can withdraw before [`Self::expires_at`].
    ///
    /// The entry it names has to be kept in a list the status issuer publishes; that
    /// is not done here.
    pub status: Option<&'a StatusReference>,
}

/// Build and sign an SD-JWT VC over `payload`.
///
/// The passport sits under one claim, [`PASSPORT_CLAIM`]. The root holds the
/// claims the Issuer sets (`iss`, `vct`, `iat`, and `exp`, `nbf`, `cnf` and `status`
/// when they are given) and nothing else, so no passport member can be read as a
/// registered claim of the credential. The passport has a
/// lifecycle `status`; at the root that name is the profile's reference to a Token
/// Status List.
///
/// Every claim of the passport the policy classifies as anything other than
/// [`DisclosureClass::Public`] is concealed — at every depth, in both scopes.
/// Public claims travel in cleartext, which is correct and is the point: the
/// public view of a passport is public, and hiding it behind a disclosure would
/// make an anonymous read require a holder to cooperate.
///
/// # What is left out, and not concealed
///
/// - The passport's own signatures and its seal. A signature contains the text it signs, so one
///   that is disclosed shows every field in that text. The credential has a signature of its own.
/// - `lintResult`, the operator's own note on how plausible the data looks. It is in no view either.
/// - The hash over the product data in `complianceResult`, and each note about a field that not
///   everybody who sees the note may see: a reader could work a concealed value out from either.
/// - The `inputHash` in a calculation's `receipt`, for the same reason. What a credential carries of
///   the receipt says which rules were applied and is no evidence for an audit. Whoever audits the
///   calculation takes the whole receipt from the view for an authority or from the stored passport.
///
/// See [`without_revealing_details`].
///
/// # The claims the Issuer sets are never concealed
///
/// RFC 9901 clause 9.7: *"An Issuer MUST NOT allow any content to be selectively
/// disclosable that is critical for evaluating the SD-JWT's authenticity or
/// validity"*, and it names `iss`, `aud`, `exp`, `nbf` and `cnf`. A concealable
/// `exp` is one the Holder can decline to present, turning an expired credential
/// into an unbounded one. Here that holds by construction: the root claims are
/// written directly and only the passport is walked for concealment, so no policy,
/// and no schema, can reach them. `_sd_alg` is added by [`build_payload`] when
/// there is anything to conceal.
///
/// # Why "non-public" and not "per audience"
///
/// A credential is issued once and presented many times, to audiences that are
/// not known at issuance and whose definitions are not settled in law. Grouping
/// disclosures by audience at issuance would bake today's audience taxonomy into
/// an artefact that has to outlive it. Concealing by *class* leaves the
/// audience decision where it belongs — at presentation — and is what makes a
/// later reclassification cost nothing.
///
/// # Errors
///
/// [`SdJwtVcError::PayloadNotAnObject`] if `payload` is not a JSON object,
/// [`SdJwtVcError::ReservedMember`] if a member of it is named `_sd`, `_sd_alg` or
/// `...`, which a Verifier would drop,
/// [`SdJwtVcError::EmptyValidityWindow`] if the credential would expire when it is
/// issued or before it starts, [`SdJwtVcError::Unbounded`] if it has neither an `exp`
/// nor a status reference, [`SdJwtVcError::MalformedStatus`] if the status reference
/// is one [`verify`](super::verify) would refuse, an empty `uri`, and
/// [`SdJwtVcError::Signing`] if the key store cannot
/// sign.
pub fn issue(
    store: &dyn KeyBackend,
    key_id: &str,
    payload: &Value,
    policy: &ProductGroupAccessPolicy,
    credential: &Issuance<'_>,
) -> Result<SdJwt, SdJwtVcError> {
    // The document as it was handed in, before anything is left out of it.
    if let Some(name) = payload
        .as_object()
        .and_then(crate::jose::document_reserved_member)
    {
        return Err(SdJwtVcError::ReservedMember { name });
    }
    let payload = without_revealing_details(payload, policy);
    let Some(object) = payload.as_object() else {
        return Err(SdJwtVcError::PayloadNotAnObject);
    };
    match credential.expires_at {
        // A credential that expires when it is issued, or before it starts, verifies
        // nowhere. That is a mistake of the Issuer's, and a Holder would find it at
        // the first presentation, so it is refused here.
        Some(expires_at) => {
            if expires_at <= credential.issued_at
                || credential
                    .not_before
                    .is_some_and(|not_before| not_before >= expires_at)
            {
                return Err(SdJwtVcError::EmptyValidityWindow);
            }
        }
        // With no `exp`, only a status list can end it.
        None if credential.status.is_none() => return Err(SdJwtVcError::Unbounded),
        None => {}
    }
    // `verify` holds `status` to a reference it can read. `StatusReference` has public
    // fields, so one it cannot read, an empty `uri`, could otherwise be signed into
    // a credential this crate then refuses. Held to the same reading before signing.
    if let Some(reference) = credential.status {
        let mut written = Map::new();
        written.insert("status".to_owned(), reference.to_claim());
        StatusReference::from_claims(&written).map_err(|_| SdJwtVcError::MalformedStatus)?;
    }

    let mut claims = Map::new();
    // Clause 2.2.2: `iss` identifies the issuer and, being an HTTPS URI, selects
    // the JWT VC Issuer Metadata key-discovery mechanism of clause 2.5.
    claims.insert(
        "iss".to_owned(),
        Value::String(credential.issuer.to_owned()),
    );
    claims.insert("vct".to_owned(), Value::String(credential.vct.to_owned()));
    claims.insert("iat".to_owned(), Value::Number(credential.issued_at.into()));
    // Clause 2.2.2, and RFC 9901 clause 9.7, which names both: written at the root,
    // where nothing below walks for concealment, so neither can be a Disclosure.
    if let Some(expires_at) = credential.expires_at {
        claims.insert("exp".to_owned(), Value::Number(expires_at.into()));
    }
    if let Some(not_before) = credential.not_before {
        claims.insert("nbf".to_owned(), Value::Number(not_before.into()));
    }
    // Clause 2.2.2.3: REQUIRED when Key Binding is to be supported, and never in a
    // Disclosure.
    if let Some(key) = credential.holder_key {
        claims.insert("cnf".to_owned(), holder_key_confirmation(key));
    }
    // Clause 2.2.2.3: never in a Disclosure, and in the clear here because the root
    // is written directly.
    if let Some(reference) = credential.status {
        claims.insert("status".to_owned(), reference.to_claim());
    }

    let mut disclosures = Vec::new();
    let mut segments: Vec<Option<String>> = Vec::new();
    let concealed = conceal_object(
        object,
        policy,
        DocumentScope::Envelope,
        &mut segments,
        &mut disclosures,
    )?;
    claims.insert(PASSPORT_CLAIM.to_owned(), Value::Object(concealed));

    // `_sd_alg` goes once, at the root, when any object carries an `_sd` array. An object
    // that could hide a member and hides none carries decoys alone, so the disclosures
    // are not the test.
    let carries_sd = claims.values().any(carries_sd);
    let jwt_payload = build_payload(claims, carries_sd);
    // The `kid` is the key's thumbprint URI, which is the `kid` of its entry in
    // the issuer metadata's key set (clause 4.2) and not the DID URL a
    // `did:web` verifier would use: this profile names no DID method. It is taken
    // from the key that signs, loaded once, so a rotation cannot come between the
    // two.
    let key = store
        .load_key(key_id)
        .map_err(|e| SdJwtVcError::Signing(e.to_string()))?;
    let kid = key.public_key().thumbprint_uri();
    let jwt = dpp_crypto::jws::sign_typed_with(&key, &jwt_payload, &kid, Some(TYP), None)
        .map_err(|e| SdJwtVcError::Signing(e.to_string()))?;

    Ok(SdJwt::new(jwt, disclosures))
}

/// Conceal one object's non-public members, then descend into what remains.
///
/// A concealed member's whole value travels inside its disclosure, subtree and
/// all, so there is nothing left to descend into for that branch — hiding a
/// field hides everything under it, which is the same containment the access
/// filter gives by dropping the branch.
fn conceal_object(
    object: &Map<String, Value>,
    policy: &ProductGroupAccessPolicy,
    scope: DocumentScope,
    segments: &mut Vec<Option<String>>,
    disclosures: &mut Vec<Disclosure>,
) -> Result<Map<String, Value>, SdJwtVcError> {
    // Classify first, so the predicate handed to `conceal` is a lookup rather
    // than a policy call — `conceal` decides nothing about disclosure, and this
    // keeps it that way.
    let mut hide = std::collections::HashSet::new();
    for key in object.keys() {
        segments.push(Some(key.clone()));
        let borrowed: Vec<&str> = segments.iter().flatten().map(String::as_str).collect();
        let class = policy.disclosure_for_path(&borrowed, scope);
        drop(borrowed);
        segments.pop();
        if class != DisclosureClass::Public {
            hide.insert(key.clone());
        }
    }

    // How many members the schema lets this object hold above `Public`. The `_sd` array
    // is padded to that, so a passport that lacks an optional member carries as many
    // digests as one that has it. `0` is no count, and `conceal_to` then rounds to a
    // bucket.
    let keys: Vec<&str> = position(segments, scope).into_iter().flatten().collect();
    let at_least = policy.concealable_members(&keys, scope);

    let (mut kept, mut produced) = conceal_to(object, |name| hide.contains(name), at_least)?;
    disclosures.append(&mut produced);

    // Descend into the members that stayed in cleartext.
    for (key, value) in kept.iter_mut() {
        if key == "_sd" {
            continue;
        }
        // The key is classified in the scope it sits in; its children in the
        // scope it opens. Crossing at the child keeps `productGroupData` an
        // envelope field, so a product group's schema cannot reclassify the
        // container it is carried in.
        let child_scope = if scope == DocumentScope::ProductGroupData || key == PRODUCT_GROUP_DATA {
            DocumentScope::ProductGroupData
        } else {
            DocumentScope::Envelope
        };
        segments.push(Some(key.clone()));
        descend(value, policy, child_scope, segments, disclosures)?;
        segments.pop();
    }

    Ok(kept)
}

/// Where `segments` leads, from the root of the scope's document: for `productGroupData`, the path
/// below it, where the schema's keys start. A segment is an object key, or `None` for a step into an
/// array.
fn position(segments: &[Option<String>], scope: DocumentScope) -> Vec<Option<&str>> {
    let from_root = segments.iter().map(Option::as_deref);
    if scope == DocumentScope::ProductGroupData {
        from_root
            .skip_while(|segment| *segment != Some(PRODUCT_GROUP_DATA))
            .skip(1)
            .collect()
    } else {
        from_root.collect()
    }
}

/// Whether any object in `value` carries an `_sd` array.
fn carries_sd(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.contains_key("_sd") || map.values().any(carries_sd),
        Value::Array(items) => items.iter().any(carries_sd),
        _ => false,
    }
}

/// Walk into a value that stayed in cleartext.
///
/// Arrays add no classification key and do not change scope — an element sits
/// exactly where its key sits — which mirrors the access filter's walk so the
/// two cannot disagree about where a class applies. Only a language map's
/// position reads the step into one.
fn descend(
    value: &mut Value,
    policy: &ProductGroupAccessPolicy,
    scope: DocumentScope,
    segments: &mut Vec<Option<String>>,
    disclosures: &mut Vec<Disclosure>,
) -> Result<(), SdJwtVcError> {
    // A language map is one value, already covered by the class of the field that holds it, and the
    // access filter stops at it too.
    if scope == DocumentScope::ProductGroupData
        && policy.is_language_map(&position(segments, scope), value)
    {
        return Ok(());
    }
    match value {
        Value::Object(map) => {
            *map = conceal_object(map, policy, scope, segments, disclosures)?;
        }
        Value::Array(items) => {
            segments.push(None);
            for item in items {
                descend(item, policy, scope, segments, disclosures)?;
            }
            segments.pop();
        }
        _ => {}
    }
    Ok(())
}
