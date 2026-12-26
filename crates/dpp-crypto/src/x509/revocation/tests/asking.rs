//! How a certificate stands, by one list or one response.

use chrono::{DateTime, Utc};

use super::super::{RevocationData, Standing, standing_of};
use crate::x509::certificate::GivenCertificate;
use crate::x509::test_support::{Authority, june};

pub(super) fn standing_at(
    certificate: &Authority,
    issuer: &Authority,
    data: &RevocationData<'_>,
    at: DateTime<Utc>,
) -> Standing {
    let certificate = GivenCertificate::read(&certificate.certificate).expect("a certificate");
    let issuer = GivenCertificate::read(&issuer.certificate).expect("a certificate");
    standing_of(&certificate, &issuer, data, at)
}

/// On 15 June, with data from the 14th that counts until the 21st.
pub(super) fn by_list(certificate: &Authority, issuer: &Authority, list: Vec<u8>) -> Standing {
    let data = RevocationData {
        lists: &[list],
        ..RevocationData::default()
    };
    standing_at(certificate, issuer, &data, june(15))
}

pub(super) fn by_response(
    certificate: &Authority,
    issuer: &Authority,
    response: Vec<u8>,
) -> Standing {
    let data = RevocationData {
        responses: &[response],
        ..RevocationData::default()
    };
    standing_at(certificate, issuer, &data, june(15))
}
