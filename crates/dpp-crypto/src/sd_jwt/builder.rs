//! Concealing claims, and reading a concealed token back.

use rand::RngExt;
use serde_json::{Map, Value};

use super::disclosure::{Disclosure, RESERVED, SD_HASH_ALG, decoy_digest, digest_of};
use super::error::{DisclosureError, SdJwtError};

/// The claim carrying an object's digests, RFC 9901 clause 4.2.4.1.
pub(crate) const SD_CLAIM: &str = "_sd";
/// The claim naming the hash algorithm, RFC 9901 clause 4.1.1.
pub(crate) const SD_ALG_CLAIM: &str = "_sd_alg";
/// The one key of the object that stands in for a concealed array element, RFC
/// 9901 clause 4.2.4.2.
pub(crate) const ARRAY_ELEMENT_CLAIM: &str = "...";
/// How deep a value may sit in the processed payload, the top-level object being
/// at depth 0.
///
/// 127 is the deepest a value sits in a document `serde_json` parses: it reads
/// 127 nested objects or arrays and refuses the 128th. The bound has to be set
/// again here because each Disclosure is parsed on its own, so that limit holds
/// for one Disclosure and not for Disclosures nested inside one another.
/// Processing recurses on the depth, so it needs a bound of its own.
const MAX_DEPTH: usize = 127;
/// The count the digests of one object, or the placeholders of one array, are
/// rounded up to a multiple of.
///
/// Clause 4.2.5's decoys exist so that the length of an `_sd` array does not tell a
/// reader how many claims were withheld. The RFC gives no count: its privacy
/// considerations (section 10.4) call the number a trade-off between the size of the
/// token and the privacy of the data. The count is rounded, and not drawn at
/// random, so that issuing the same data twice gives the same length and an observer
/// of several tokens cannot take the smallest as the real count. It is rounded up to
/// a multiple, and not to a fixed minimum, so that a large object does not show its
/// exact count past the minimum. An object that hides one claim and one that hides
/// eight carry the same number of digests; one that hides nine carries sixteen.
///
/// Eight keeps the cost of an object that hides little to seven decoys, about 430
/// bytes in the token. A constant cannot know how many an object could hold, so it
/// does not hide that for every object.
const DECOY_BUCKET: usize = 8;

/// How many decoys an object or array that hides `real` things carries. None when
/// it hides nothing, because it then carries no `_sd` array at all.
fn decoys_for(real: usize) -> usize {
    real.next_multiple_of(DECOY_BUCKET) - real
}

/// Replace the named members of `object` with digests, returning the rewritten
/// object and the disclosures that reopen it.
///
/// `conceal_if` decides, per member name, whether that member is hidden. It is a
/// predicate rather than a list because the caller classifying a passport is
/// walking a tree and already knows the answer at each node; handing it a list
/// would make it build one.
///
/// Members not selected are left in cleartext. Nested objects are **not**
/// descended into — a caller that wants a nested member concealed calls this on
/// that object too, which is what keeps the digest attached to the object the
/// claim actually sits in, as clause 4.2.4.1 requires.
///
/// `_sd` is omitted entirely when nothing is concealed, per clause 4.2.4.1's
/// note that an issuer may omit it to save space; `_sd_alg` is added only at the
/// top level by [`build_payload`].
///
/// **When something is concealed, `_sd` is padded with decoy digests** (clause
/// 4.2.5) until its length is a multiple of eight, so the length does not give the
/// number of claims withheld. A decoy has no Disclosure, which a verifier reads as a
/// digest nobody holds and ignores (clause 7.1 step 3.c.i). The returned
/// disclosures are the real ones only. What this does not hide is the number to
/// within eight, and whether an object concealed anything at all.
pub fn conceal(
    object: &Map<String, Value>,
    conceal_if: impl FnMut(&str) -> bool,
) -> Result<(Map<String, Value>, Vec<Disclosure>), SdJwtError> {
    conceal_to(object, conceal_if, 0)
}

/// [`conceal`] for a caller that knows how many members the object could hide.
///
/// `at_least` is that count, and `_sd` is padded with decoys to the larger of it and
/// the number actually hidden, with no bucket. Every object of one shape then carries
/// the same number of digests whatever it hides, from none to all, and a passport that
/// lacks an optional member looks like one that has it. A bucket cannot do that: it
/// does not know how many members an object could hold, so it hides the count only to
/// within eight.
///
/// When `at_least` is above zero, an object that hides nothing still gets an `_sd`
/// array, of decoys alone, so that it looks like one that did. That object returns no
/// disclosures, and [`build_payload`] adds `_sd_alg` only when it is told something was
/// concealed, so a caller must tell it so whenever any `_sd` array was written, not
/// only when a disclosure was returned.
///
/// A count below the number hidden adds no decoys: the token is valid and shows the
/// exact number, as an object with no count would. `at_least` of zero is [`conceal`]:
/// a bucket of eight, and no `_sd` at all when nothing is hidden.
///
/// # Errors
///
/// [`DisclosureError::ReservedClaimName`] when `object` has a member `_sd`, `_sd_alg` or
/// `...`, hidden or not. A verifier would read it as part of the mechanism and drop it.
pub fn conceal_to(
    object: &Map<String, Value>,
    mut conceal_if: impl FnMut(&str) -> bool,
    at_least: usize,
) -> Result<(Map<String, Value>, Vec<Disclosure>), SdJwtError> {
    let mut kept = Map::new();
    let mut disclosures = Vec::new();

    for (name, value) in object {
        if conceal_if(name) {
            disclosures.push(Disclosure::new(name.clone(), value.clone())?);
        } else if RESERVED.contains(&name.as_str()) {
            return Err(DisclosureError::ReservedClaimName.into());
        } else {
            kept.insert(name.clone(), value.clone());
        }
    }

    let decoys = if at_least == 0 {
        decoys_for(disclosures.len())
    } else {
        at_least.saturating_sub(disclosures.len())
    };
    if !disclosures.is_empty() || decoys > 0 {
        // Clause 4.2.4.1: "The Issuer MUST hide the original order of the claims
        // in the array." Sorting satisfies it deterministically — the clause
        // names sorting alphanumerically as an acceptable method and says the
        // precise one does not matter "as long as it does not depend on the
        // original order of elements". Deterministic beats random here because
        // it makes the issued bytes reproducible from the disclosures for a
        // given salt set, which is what lets a test pin them.
        //
        // The decoys go in before the sort, so they land among the real digests at
        // positions that follow the digests' values and nothing else. Appended
        // after it, the last ones would be the decoys.
        let mut digests: Vec<Value> = disclosures
            .iter()
            .map(|d| Value::String(d.digest()))
            .collect();
        digests.extend((0..decoys).map(|_| Value::String(decoy_digest())));
        digests.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
        kept.insert(SD_CLAIM.to_owned(), Value::Array(digests));
    }

    Ok((kept, disclosures))
}

/// Replace the chosen elements of `items` with placeholders, returning the
/// rewritten array and the disclosures that reopen it.
///
/// `conceal_if` is given an element's position and value and decides whether it
/// is hidden. Each hidden element becomes `{"...": "<digest>"}` **in the position
/// it came from** (clause 4.2.4.2), and gets a Disclosure with a salt of its own.
///
/// Unlike [`conceal`], nothing is sorted. The digests of an object's members are
/// an unordered set, so clause 4.2.4.1 asks the issuer to hide their order; an
/// array's order is the data, and the placeholders have to keep it.
///
/// **When an element is hidden, the array gains decoy placeholders** (clause 4.2.5)
/// until the number of placeholders is a multiple of eight, so the array's length
/// does not give the number hidden. A decoy is `{"...": "<digest>"}` with no
/// Disclosure, and a verifier removes it with any other placeholder it holds
/// nothing for (clause 7.1 step 3.d). Each goes at a position drawn uniformly among
/// the array's, so the placeholders that stand for something are not the ones
/// before the decoys. The returned disclosures are the real ones only.
///
/// **It does not descend,** on purpose: an element that is itself an array or an
/// object is hidden whole or left whole, and a caller wanting something inside it
/// concealed calls [`conceal`] or this on that value first.
///
/// # Errors
///
/// [`DisclosureError::ReservedClaimName`] when an element left in the clear is
/// itself `{"...": "<text>"}`. A verifier would take it for a placeholder and drop
/// it, and the reader would never learn that the array had it.
pub fn conceal_elements(
    items: &[Value],
    mut conceal_if: impl FnMut(usize, &Value) -> bool,
) -> Result<(Vec<Value>, Vec<Disclosure>), SdJwtError> {
    let mut kept = Vec::with_capacity(items.len());
    let mut disclosures = Vec::new();

    for (position, item) in items.iter().enumerate() {
        if conceal_if(position, item) {
            let disclosure = Disclosure::element(item.clone());
            kept.push(placeholder(&disclosure.digest()));
            disclosures.push(disclosure);
        } else if placeholder_digest(item).is_some() {
            return Err(DisclosureError::ReservedClaimName.into());
        } else {
            kept.push(item.clone());
        }
    }

    // One at a time, each into any of the gaps the array has by then. That draws
    // every arrangement of the decoys among the elements with equal probability.
    for _ in 0..decoys_for(disclosures.len()) {
        let at = crate::os_rng().random_range(0..=kept.len());
        kept.insert(at, placeholder(&decoy_digest()));
    }

    Ok((kept, disclosures))
}

/// `{"...": "<digest>"}`, the whole of what stands in an array for one element.
fn placeholder(digest: &str) -> Value {
    let mut object = Map::new();
    object.insert(
        ARRAY_ELEMENT_CLAIM.to_owned(),
        Value::String(digest.to_owned()),
    );
    Value::Object(object)
}

/// The digest an array element stands for, if the element is a placeholder.
///
/// Clause 7.1 step 3.b.ii: an object with **one** key, that key being `...` and
/// its value a string. Anything else, an object with a second key or a value that
/// is not a string, is an ordinary object and is left to be read as one.
pub(super) fn placeholder_digest(item: &Value) -> Option<&str> {
    let object = item.as_object()?;
    if object.len() != 1 {
        return None;
    }
    object.get(ARRAY_ELEMENT_CLAIM)?.as_str()
}

/// A parsed SD-JWT: the issuer-signed JWT, verbatim, plus the disclosures that
/// travelled with it.
///
/// The JWT is kept as the exact string it arrived as. A presentation forwards it
/// untouched — the holder never re-signs, so any re-serialisation here would
/// invalidate a signature the holder cannot remake.
#[derive(Debug, Clone)]
pub struct SdJwt {
    jwt: String,
    disclosures: Vec<Disclosure>,
    key_binding_jwt: Option<String>,
}

impl SdJwt {
    /// Assemble from an already-signed JWT and its disclosures.
    pub fn new(jwt: String, disclosures: Vec<Disclosure>) -> Self {
        Self {
            jwt,
            disclosures,
            key_binding_jwt: None,
        }
    }

    /// Read the combined format of RFC 9901 clause 4:
    /// `<JWT>~<Disclosure>~...~<optional KB-JWT>`.
    ///
    /// The trailing `~` is required by the format and is what distinguishes
    /// "no key binding" from a truncated token. So a last segment that is not a
    /// compact JWS is refused: it is a Disclosure that lost its `~`, and reading
    /// it as a Key Binding JWT would drop its claim without a word. The Key
    /// Binding JWT itself is not read beyond its shape.
    pub fn parse(serialised: &str) -> Result<Self, SdJwtError> {
        let segments: Vec<&str> = serialised.split('~').collect();
        let [jwt, rest @ .., last] = segments.as_slice() else {
            return Err(SdJwtError::NotAnSdJwt);
        };
        if !last.is_empty() && !is_compact_jws(last) {
            return Err(SdJwtError::MalformedKeyBinding);
        }
        let disclosures = rest
            .iter()
            .map(|s| Disclosure::parse(s))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            jwt: (*jwt).to_owned(),
            disclosures,
            key_binding_jwt: (!last.is_empty()).then(|| (*last).to_owned()),
        })
    }

    /// The combined format, for transmission.
    pub fn serialise(&self) -> String {
        let mut out = String::from(&self.jwt);
        for d in &self.disclosures {
            out.push('~');
            out.push_str(d.encoded());
        }
        out.push('~');
        if let Some(kb) = &self.key_binding_jwt {
            out.push_str(kb);
        }
        out
    }

    /// The issuer-signed JWT, for [`crate::jws::verifier::verify_jws`].
    pub fn jwt(&self) -> &str {
        &self.jwt
    }

    /// The disclosures currently attached, **unauthenticated**.
    ///
    /// 🚨 A disclosure here has not been matched against the signed `_sd`
    /// digests. [`Self::parse`] reads the serialisation; it does not check that
    /// what arrived is what the issuer committed to. So anyone can append a
    /// forged disclosure to an untouched, validly signed credential, and it
    /// comes back from this method looking exactly like a real one — the
    /// signature still verifies, because the signature never covered this list.
    ///
    /// Treat every value here as attacker-supplied until
    /// [`Self::disclosed_payload`] has succeeded, and read the claim from *its*
    /// output rather than from here. That is the call which recomputes each
    /// digest — and it refuses the whole token when one matches nothing
    /// ([`SdJwtError::UnusedDisclosures`]) rather than quietly leaving it out,
    /// so its failure means tampering rather than a claim you did not get.
    ///
    /// This method exists for inspection — counting what travelled, rendering a
    /// presentation, choosing what to reveal next — none of which is a trust
    /// decision.
    pub fn disclosures(&self) -> &[Disclosure] {
        &self.disclosures
    }

    /// Whether a Key Binding JWT is attached. Only
    /// [`Self::disclosed_payload_with_key_binding`] reads one.
    pub fn has_key_binding(&self) -> bool {
        self.key_binding_jwt.is_some()
    }

    pub(super) fn key_binding_jwt(&self) -> Option<&str> {
        self.key_binding_jwt.as_deref()
    }

    /// This SD-JWT with `key_binding_jwt` attached, which makes it an SD-JWT+KB.
    pub(super) fn bound(mut self, key_binding_jwt: String) -> Self {
        self.key_binding_jwt = Some(key_binding_jwt);
        self
    }

    /// The digests of every disclosure carrying `claim_name`. An array element has
    /// no name, so none of them is among these.
    ///
    /// This matches a name at any depth and brings nothing above it, so a nested
    /// claim chosen this way is refused by [`Self::present`] until its parents are
    /// added. [`Self::digests_for_paths`] chooses by path instead, and reaches the
    /// parents and the array elements this cannot.
    ///
    /// Plural on purpose. One claim name can occur at several places in a
    /// credential — RFC 9901 clause 9.3 says so explicitly, which is why each
    /// occurrence gets its own salt — so "the disclosure for `name`" is not
    /// always a single thing. A caller that gets two digests back is being told
    /// that revealing "name" is an ambiguous instruction, and has to choose.
    pub fn digests_for_claim(&self, claim_name: &str) -> Vec<String> {
        self.disclosures
            .iter()
            .filter(|d| d.claim_name() == Some(claim_name))
            .map(Disclosure::digest)
            .collect()
    }

    /// A presentation carrying only the disclosures whose digests are listed.
    ///
    /// The signed JWT is forwarded unchanged, so the result still verifies
    /// against the issuer's key. Disclosures not listed keep their digests in
    /// the token and their values do not travel — which is the whole point, and
    /// is asserted over the presentation bytes in this module's tests rather
    /// than inferred from this being the intent.
    ///
    /// # Why digests and not claim names
    ///
    /// A digest identifies one disclosure; a claim name may identify several.
    /// Selecting by name meant that revealing a claim also revealed every
    /// *other* disclosure that happened to share its name — a value the holder
    /// did not choose to release, leaving by the door built to stop exactly
    /// that. Use [`Self::digests_for_claim`] to go from a name to the digests,
    /// where the ambiguity is visible instead of silently resolved, or
    /// [`Self::digests_for_paths`] to go from claim paths, which names one claim
    /// and the Disclosures above it and no other.
    ///
    /// Digests that match nothing are ignored rather than rejected: asking for
    /// a claim that was issued in cleartext is asking for something the
    /// presentation already carries.
    ///
    /// # Errors
    ///
    /// The two duties clause 7.2 gives a Holder that this function can see.
    ///
    /// [`SdJwtError::KeyBindingAttached`] if this token carries a Key Binding
    /// JWT. An Issuer provides an SD-JWT, not an SD-JWT+KB, and a Holder MUST
    /// reject one. Its Key Binding JWT was made over some other selection of
    /// Disclosures, so passing it on would bind this one to nothing.
    ///
    /// Whatever [`Self::disclosed_payload`] refuses the presentation for, and in
    /// particular [`SdJwtError::UnusedDisclosures`] for a Disclosure chosen
    /// without the one whose value holds its digest. Step 2 requires each chosen
    /// Disclosure to be referenced by the Issuer-signed JWT or by another chosen
    /// one, and reading the presentation the way a Verifier will (clause 7.1 step
    /// 5) is that check. A Verifier would refuse the whole token, so it is refused
    /// here, where the Holder can still choose again.
    pub fn present(&self, reveal_digests: &[&str]) -> Result<Self, SdJwtError> {
        if self.key_binding_jwt.is_some() {
            return Err(SdJwtError::KeyBindingAttached);
        }
        let presentation = Self {
            jwt: self.jwt.clone(),
            disclosures: self
                .disclosures
                .iter()
                .filter(|d| reveal_digests.contains(&d.digest().as_str()))
                .cloned()
                .collect(),
            key_binding_jwt: None,
        };
        presentation.disclosed_payload()?;
        Ok(presentation)
    }

    /// The payload with every supplied disclosure substituted back in, and every
    /// `_sd` / `_sd_alg` artefact removed.
    ///
    /// This is RFC 9901 clause 7.1's processing, minus the signature check,
    /// which is [`crate::jws::verifier::verify_jws`] and is the caller's to run.
    ///
    /// # Errors
    ///
    /// [`SdJwtError::UnusedDisclosures`] if any disclosure's digest is absent
    /// from the token. That is the tamper signal: change a disclosed value and
    /// its digest stops matching, so the disclosure goes unused and the whole
    /// credential is refused rather than the claim quietly vanishing.
    ///
    /// [`SdJwtError::DuplicateDigest`] if one digest appears twice — whether in
    /// the disclosures supplied or in the token's own `_sd` arrays. Clause 4.1:
    /// *"The same digest value MUST NOT appear more than once in the SD-JWT."*
    pub fn disclosed_payload(&self) -> Result<Map<String, Value>, SdJwtError> {
        let payload = decode_jwt_payload(&self.jwt)?;

        if let Some(alg) = payload.get(SD_ALG_CLAIM) {
            let named = alg.as_str().unwrap_or_default();
            if named != SD_HASH_ALG {
                return Err(SdJwtError::UnsupportedHashAlg(named.to_owned()));
            }
        }

        // Built one at a time rather than `collect`ed, because a map silently
        // keeps the last of two equal keys — so collecting would *implement*
        // the duplicate-tolerance clause 4.1 forbids, and hide it behind a
        // disclosure count that still added up.
        let mut by_digest: std::collections::HashMap<String, &Disclosure> =
            std::collections::HashMap::new();
        for d in &self.disclosures {
            let digest = digest_of(d.encoded());
            if by_digest.insert(digest.clone(), d).is_some() {
                return Err(SdJwtError::DuplicateDigest(digest));
            }
        }

        let mut used = 0usize;
        let mut seen_digests = std::collections::HashSet::new();
        let mut object = Value::Object(payload);
        substitute(&mut object, &by_digest, &mut used, &mut seen_digests, 0)?;

        if used != by_digest.len() {
            return Err(SdJwtError::UnusedDisclosures(by_digest.len() - used));
        }

        match object {
            Value::Object(map) => Ok(map),
            _ => Err(SdJwtError::PayloadNotAnObject),
        }
    }
}

/// Walk a value, replacing every `_sd` digest that has a matching disclosure and
/// stripping the mechanism's own claims as it goes.
fn substitute(
    value: &mut Value,
    by_digest: &std::collections::HashMap<String, &Disclosure>,
    used: &mut usize,
    seen_digests: &mut std::collections::HashSet<String>,
    depth: usize,
) -> Result<(), SdJwtError> {
    if depth > MAX_DEPTH {
        return Err(SdJwtError::TooDeep(MAX_DEPTH));
    }
    match value {
        Value::Object(map) => {
            // Step 3.b.i reads only an `_sd` that "refers to an array of
            // strings". Any other `_sd` carries no digests and is dropped with the
            // rest of them (step 3.e); it conceals nothing, so it hides nothing.
            // A Disclosure that only such an array could have matched is then
            // unreferenced, and step 5 refuses the token, rather than the
            // strings beside a stray number being read and the number ignored.
            let digests: Vec<String> = match map.remove(SD_CLAIM) {
                Some(Value::Array(items)) if items.iter().all(Value::is_string) => items
                    .into_iter()
                    .filter_map(|item| match item {
                        Value::String(digest) => Some(digest),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            // Step 3.f removes `_sd_alg` from the top level, and clause 4.1.1
            // forbids it anywhere else. Stripping a nested one would delete a
            // claim without a word, so it is refused.
            if depth == 0 {
                map.remove(SD_ALG_CLAIM);
            } else if map.contains_key(SD_ALG_CLAIM) {
                return Err(SdJwtError::NestedHashAlg);
            }

            for digest in digests {
                // Clause 4.1's "MUST NOT appear more than once" is about the
                // whole SD-JWT, not one `_sd` array, so the set spans the walk.
                // Checked for *every* embedded digest, matched or not: an
                // unmatched digest repeated across two objects is still a
                // malformed token, and removing the arrays would otherwise make
                // it indistinguishable from a well-formed one.
                if !seen_digests.insert(digest.clone()) {
                    return Err(SdJwtError::DuplicateDigest(digest));
                }
                if let Some(d) = by_digest.get(&digest) {
                    // Step 3.c.ii.1: a two-element Disclosure has no name to
                    // insert under, and is not what an `_sd` array refers to.
                    let Some(name) = d.claim_name() else {
                        return Err(SdJwtError::WrongDisclosureKind(digest));
                    };
                    if map.contains_key(name) {
                        return Err(SdJwtError::ClaimCollision(name.to_owned()));
                    }
                    map.insert(name.to_owned(), d.claim_value().clone());
                    *used += 1;
                }
            }

            // Descend after substituting, so a disclosure whose value is itself
            // an object carrying `_sd` is opened too.
            for (_, v) in map.iter_mut() {
                substitute(v, by_digest, used, seen_digests, depth + 1)?;
            }
            Ok(())
        }
        Value::Array(items) => {
            // Rebuilt, not edited in place, because a placeholder with no
            // Disclosure is removed (clause 7.1 step 3.d) and one with a
            // Disclosure is replaced by what it discloses, which is then read
            // for placeholders and `_sd` arrays of its own (clause 4.2.6).
            let mut kept = Vec::with_capacity(items.len());
            for mut item in std::mem::take(items) {
                let Some(digest) = placeholder_digest(&item) else {
                    substitute(&mut item, by_digest, used, seen_digests, depth + 1)?;
                    kept.push(item);
                    continue;
                };
                // The same set as `_sd`: clause 4.1 forbids a digest twice in the
                // whole SD-JWT, whichever way it is embedded.
                if !seen_digests.insert(digest.to_owned()) {
                    return Err(SdJwtError::DuplicateDigest(digest.to_owned()));
                }
                // No Disclosure: the issuer hid this element and the holder did
                // not reveal it, or it is a decoy. Either way it is not there.
                let Some(d) = by_digest.get(digest) else {
                    continue;
                };
                if !d.is_array_element() {
                    return Err(SdJwtError::WrongDisclosureKind(digest.to_owned()));
                }
                *used += 1;
                let mut revealed = d.claim_value().clone();
                substitute(&mut revealed, by_digest, used, seen_digests, depth + 1)?;
                kept.push(revealed);
            }
            *items = kept;
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Three non-empty base64url parts joined by dots, RFC 7515's compact form. A
/// Disclosure is base64url alone, so it never has the dots.
fn is_compact_jws(segment: &str) -> bool {
    let mut parts = 0;
    let all_base64url = segment.split('.').all(|part| {
        parts += 1;
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    });
    all_base64url && parts == 3
}

pub(super) fn decode_jwt_payload(jwt: &str) -> Result<Map<String, Value>, SdJwtError> {
    use base64::Engine;
    let payload_b64 = jwt.split('.').nth(1).ok_or(SdJwtError::MalformedJwt)?;
    if jwt.split('.').count() != 3 {
        return Err(SdJwtError::MalformedJwt);
    }
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload_b64)
        .map_err(|_| SdJwtError::MalformedJwt)?;
    match serde_json::from_slice(&bytes) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err(SdJwtError::PayloadNotAnObject),
        Err(_) => Err(SdJwtError::MalformedJwt),
    }
}

/// Build a signable SD-JWT payload from an object [`conceal`] has rewritten.
///
/// Adds `_sd_alg` when anything was concealed and leaves it off otherwise, since
/// clause 4.1.1 only requires the claim where selectively disclosable claims
/// exist. It goes at the **top level of the payload only**, once, however deeply
/// the concealment reaches — which is why this is a separate step from
/// [`conceal`] rather than something `conceal` could do for itself.
pub fn build_payload(mut object: Map<String, Value>, concealed_any: bool) -> Value {
    if concealed_any {
        object.insert(
            SD_ALG_CLAIM.to_owned(),
            Value::String(SD_HASH_ALG.to_owned()),
        );
    }
    Value::Object(object)
}
