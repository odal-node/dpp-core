//! A search in the middle of 2028.

use super::super::{CertificatePath, CertificatePathError, Given, find_path};
use crate::x509::test_support::{Authority, TIME_STAMPING, june};

pub(super) fn search(
    service: &Authority,
    others: &[&Authority],
    anchors: &[&Authority],
) -> Result<CertificatePath, CertificatePathError> {
    let others: Vec<_> = others.iter().map(|one| one.certificate.clone()).collect();
    search_in(service, &others, &[], anchors)
}

/// The same with the certificates of the caller, and those in the token.
pub(super) fn search_in(
    service: &Authority,
    more: &[Vec<u8>],
    in_token: &[Vec<u8>],
    anchors: &[&Authority],
) -> Result<CertificatePath, CertificatePathError> {
    let anchors: Vec<_> = anchors.iter().map(|one| one.certificate.clone()).collect();
    find_path(&Given {
        certificate: &service.certificate,
        more,
        in_token,
        anchors: &anchors,
        usage: TIME_STAMPING,
        at: june(15),
    })
}
