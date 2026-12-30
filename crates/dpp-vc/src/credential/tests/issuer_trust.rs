//! Which issuers a credential for each audience may come from.

use chrono::Utc;

use super::super::*;
use super::common::sample_subject;

#[test]
fn public_audience_does_not_require_an_issuer_allowlist() {
    let trusted = StaticTrustedIssuers::new(std::iter::empty::<&str>(), std::iter::empty::<&str>());

    assert!(trusted.is_trusted_for_audience("did:web:unlisted.example.com", Audience::Public));
    assert!(!trusted.is_trusted_for_audience("did:web:unlisted.example.com", Audience::Authority));
}

#[test]
fn authority_allowlisted_issuer_can_issue_authority_credential() {
    let issuer_did = "did:web:national-authority.example.com";
    let mut subject = sample_subject();
    subject.role = CredentialRole::MarketSurveillanceAuthority;
    subject.product_groups.clear();
    let cred = CredentialBuilder::new(issuer_did.into(), subject).build();
    let trusted = StaticTrustedIssuers::new(std::iter::empty::<&str>(), [issuer_did]);

    let result = verify_credential_claims_with_trust(&cred, None, None, &[], Utc::now(), &trusted);

    assert!(
        matches!(
            result,
            VerificationResult::Valid {
                role: CredentialRole::MarketSurveillanceAuthority,
                ..
            }
        ),
        "an authority-allow-listed issuer must verify an authority credential, got {result:?}"
    );
}
