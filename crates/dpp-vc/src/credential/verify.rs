use chrono::{DateTime, Utc};
use dpp_domain::PassportId;

use super::jwt::AuthenticationFailure;
use super::revocation::{RevocationOutcome, check_revocation};
use super::trust::TrustedIssuerRegistry;
use super::types::{CredentialRole, DppAccessCredential, DppCredentialSubject};
use crate::status_list::StatusList;

// ─── Verification result ────────────────────────────────────────────────────

/// Result of verifying a DPP access credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerificationResult {
    /// Credential is valid. What its holder may read of a passport is
    /// [`ProductGroup::classes_for`](dpp_domain::ProductGroup::classes_for), asked of the
    /// passport's product group with this role.
    Valid {
        role: CredentialRole,
        holder_did: String,
    },
    /// Credential has expired.
    Expired { expired_at: DateTime<Utc> },
    /// The credential's `validFrom` is later than `now`; the mirror of `Expired`.
    NotYetValid { valid_from: DateTime<Utc> },
    /// The credential could not be authenticated: the signature is invalid or
    /// cannot be verified, or the envelope is not the issuer's.
    ///
    /// The reason says which. A payload that is not a credential is
    /// [`MalformedCredential`](Self::MalformedCredential) instead, so
    /// [`AuthenticationFailure::MalformedPayload`] is never carried here.
    InvalidSignature(AuthenticationFailure),
    /// The status bit is set, so the issuer has revoked the credential.
    Revoked,
    /// The credential declares a revocation status that could not be answered:
    /// no status list was supplied, or the list supplied cannot answer for its
    /// entry (the entry's `statusPurpose` is not `revocation`, or its index is
    /// missing, not a number, or out of range). It is not valid: a caller
    /// refuses it exactly as it refuses `Revoked`, and can now tell an
    /// unavailable list from a revocation.
    RevocationIndeterminate,
    /// Credential is structurally invalid (missing fields, wrong type).
    MalformedCredential(MalformedCredentialReason),
    /// The credential's scope doesn't cover the requested resource.
    OutOfScope { reason: String },
    /// The credential's issuer DID is not in the operator's trust registry for
    /// the audience it claims to grant.
    UntrustedIssuer { issuer_did: String },
}

/// Why a credential is [`MalformedCredential`](VerificationResult::MalformedCredential).
///
/// [`Display`](std::fmt::Display) is the sentence the variant has always carried.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum MalformedCredentialReason {
    /// The credential's `type` does not include `VerifiableCredential`.
    #[error("Missing 'VerifiableCredential' type")]
    MissingCredentialType,
    /// The signed payload is not a credential: not base64url, or not the document.
    #[error("{reason}")]
    UnreadablePayload {
        /// What was wrong with it.
        reason: String,
    },
}

impl VerificationResult {
    pub fn is_valid(&self) -> bool {
        matches!(self, Self::Valid { .. })
    }
}

// ─── Verify functions ────────────────────────────────────────────────────────

/// Verify structural validity and expiration of a credential (no signature check).
///
/// Signature verification requires the issuer's public key and is done
/// separately via the JWS verifier. This function handles the credential-
/// level checks: type, expiration, and scope.
///
/// # Which passport
///
/// `passport_ids` is the passport that is asked for: its own id, and the ids of the passports
/// it replaces. A correction makes a new passport with a new id
/// ([`Passport::supersedes_id`](dpp_domain::Passport::supersedes_id)), and a credential given
/// out before the correction names the old one. With its own id alone such a credential is
/// refused.
///
/// This check has no `None`. With no id, a credential that names passports is
/// [`OutOfScope`](VerificationResult::OutOfScope), and so is every credential whose role is
/// [for named passports](CredentialRole::is_for_named_passports). Any other credential is not
/// limited to some passports, and `&[]` changes nothing for it.
pub fn verify_credential_claims(
    credential: &DppAccessCredential,
    required_product_group: Option<&str>,
    passport_ids: &[PassportId],
    now: DateTime<Utc>,
) -> VerificationResult {
    if !credential
        .credential_type
        .contains(&"VerifiableCredential".to_owned())
    {
        return VerificationResult::MalformedCredential(
            MalformedCredentialReason::MissingCredentialType,
        );
    }

    if now > credential.valid_until {
        return VerificationResult::Expired {
            expired_at: credential.valid_until,
        };
    }

    if now < credential.valid_from {
        return VerificationResult::NotYetValid {
            valid_from: credential.valid_from,
        };
    }

    if let Some(product_group) = required_product_group {
        let subjects_product_groups = &credential.credential_subject.product_groups;
        if !subjects_product_groups.is_empty()
            && !subjects_product_groups.iter().any(|s| s == product_group)
        {
            return VerificationResult::OutOfScope {
                reason: format!(
                    "Credential covers product_groups {:?}, but '{}' was requested",
                    subjects_product_groups, product_group
                ),
            };
        }
    }

    if let Some(reason) = not_for_this_passport(&credential.credential_subject, passport_ids) {
        return VerificationResult::OutOfScope { reason };
    }

    VerificationResult::Valid {
        role: credential.credential_subject.role.clone(),
        holder_did: credential.credential_subject.id.clone(),
    }
}

/// Why the credential does not cover the passport with these ids, or `None` where it does.
fn not_for_this_passport(
    subject: &DppCredentialSubject,
    passport_ids: &[PassportId],
) -> Option<String> {
    let named = &subject.passports;
    if named.is_empty() {
        return subject.role.is_for_named_passports().then(|| {
            format!(
                "The role {:?} covers only the passports a credential names, and this one names none",
                subject.role
            )
        });
    }
    (!passport_ids.iter().any(|id| named.contains(id)))
        .then(|| "The credential names other passports than the one requested".to_owned())
}

/// The checks of [`verify_credential_claims`] **and revocation**, with a fail-closed
/// policy.
///
/// **It does not look at who issued the credential**, and anybody can issue one. Use
/// [`verify_credential_with_revocation_and_trust`] before you give access on it.
///
/// `status_list` is the result of fetching the credential's status list:
/// `Some(list)` when fetched and verified, `None` when there is nothing to
/// fetch **or** the fetch failed.
///
/// **Fail-closed:** a credential that *declares* a revocation status whose list
/// is unavailable, or cannot answer for its entry, is `RevocationIndeterminate`,
/// which is not valid. Only a set status bit is `Revoked`.
///
/// `passport_ids` is the passport that is asked for, as in [`verify_credential_claims`].
pub fn verify_credential_with_revocation(
    credential: &DppAccessCredential,
    required_product_group: Option<&str>,
    passport_ids: &[PassportId],
    now: DateTime<Utc>,
    status_list: Option<&StatusList>,
) -> VerificationResult {
    let base = verify_credential_claims(credential, required_product_group, passport_ids, now);
    if !base.is_valid() {
        return base;
    }
    apply_revocation_check(base, credential, status_list)
}

/// Apply the fail-closed revocation check on top of an already-`Valid` `base`
/// result: no declared status → pass `base` through unchanged; a declared
/// status with no list, or a list that cannot answer for its entry →
/// `RevocationIndeterminate`; a set bit → `Revoked`. Shared by
/// [`verify_credential_with_revocation`] and
/// [`verify_credential_with_revocation_and_trust`], which differ only in the
/// claims check performed before this point.
fn apply_revocation_check(
    base: VerificationResult,
    credential: &DppAccessCredential,
    status_list: Option<&StatusList>,
) -> VerificationResult {
    if credential.credential_status.is_none() {
        return base;
    }
    match status_list {
        None => VerificationResult::RevocationIndeterminate,
        Some(list) => match check_revocation(credential, list) {
            RevocationOutcome::NotRevoked => base,
            RevocationOutcome::Revoked => VerificationResult::Revoked,
            RevocationOutcome::Indeterminate => VerificationResult::RevocationIndeterminate,
        },
    }
}

/// Verify structural validity, scope, and **issuer trust** of a credential
/// (no signature check — that is the JWS verifier's responsibility).
///
/// # `None` skips one check
///
/// `None` for the product group skips the check of the group, and `None` for the category that of
/// the category. Everything else is still checked. So without the category, a credential that is
/// limited to some of them can be `Valid` for a product of any other.
///
/// Pass the passport's own. Its category is
/// [`ProductGroupData::product_category`](dpp_domain::ProductGroupData::product_category), which
/// is `None` for a product that has none, and a credential that names categories does not cover
/// such a product: refuse it before you call this.
///
/// The passport cannot be skipped so. `passport_ids` is as in [`verify_credential_claims`].
pub fn verify_credential_claims_with_trust(
    credential: &DppAccessCredential,
    required_product_group: Option<&str>,
    required_product_category: Option<&str>,
    passport_ids: &[PassportId],
    now: DateTime<Utc>,
    trusted_issuers: &dyn TrustedIssuerRegistry,
) -> VerificationResult {
    let base = verify_credential_claims(credential, required_product_group, passport_ids, now);
    if !base.is_valid() {
        return base;
    }

    if let Some(required_cat) = required_product_category {
        let cats = &credential.credential_subject.product_categories;
        if !cats.is_empty() && !cats.iter().any(|c| c == required_cat) {
            return VerificationResult::OutOfScope {
                reason: format!(
                    "Credential covers product categories {:?}, but '{}' was requested",
                    cats, required_cat
                ),
            };
        }
    }

    let required_audience = credential.credential_subject.role.audience();
    if !trusted_issuers.is_trusted_for_audience(&credential.issuer, required_audience) {
        return VerificationResult::UntrustedIssuer {
            issuer_did: credential.issuer.clone(),
        };
    }

    base
}

/// Full credential verification including **revocation** and **issuer trust**,
/// with a fail-closed policy.
///
/// `None` for the product group or the category skips that one check, as in
/// [`verify_credential_claims_with_trust`]. `passport_ids` is the passport that is asked for, as
/// in [`verify_credential_claims`].
pub fn verify_credential_with_revocation_and_trust(
    credential: &DppAccessCredential,
    required_product_group: Option<&str>,
    required_product_category: Option<&str>,
    passport_ids: &[PassportId],
    now: DateTime<Utc>,
    status_list: Option<&StatusList>,
    trusted_issuers: &dyn TrustedIssuerRegistry,
) -> VerificationResult {
    let base = verify_credential_claims_with_trust(
        credential,
        required_product_group,
        required_product_category,
        passport_ids,
        now,
        trusted_issuers,
    );
    if !base.is_valid() {
        return base;
    }
    apply_revocation_check(base, credential, status_list)
}
