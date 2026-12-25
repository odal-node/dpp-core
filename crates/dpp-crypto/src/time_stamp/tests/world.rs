//! A service, its issuers, and tokens that are judged with them.

use chrono::{DateTime, Utc};
use rcgen::{CertificateParams, KeyUsagePurpose};

use super::super::{
    RevocationData, TimeStampStatement, TimeStampVerdict, Undetermined, read_time_stamp_token,
};
use super::service::Draft;
use crate::x509::test_support::{Authority, ListDraft, june, root};

const STAMPED: &[u8] = b"the signature value of a JWS";

/// Top, middle and service.
pub(super) struct World {
    pub(super) top: Authority,
    pub(super) middle: Authority,
    pub(super) service: Authority,
}

impl World {
    pub(super) fn new() -> Self {
        let top = root("Top", |_| {});
        let middle = top.issue("Middle", |_| {});
        let service = middle.service(|_| {});
        Self {
            top,
            middle,
            service,
        }
    }

    /// With another certificate for the key of the middle, which is not for lists.
    pub(super) fn with_twin() -> (Self, Authority) {
        let world = Self::new();
        let key = world.middle.copy_of_key();
        let twin = world.top.certify("Middle", key, |params| {
            not_for_lists(params);
            params.serial_number = Some(7_u64.into());
        });
        (world, twin)
    }

    /// Of 14 March 2028.
    pub(super) fn statement(&self) -> TimeStampStatement {
        let service = &self.service;
        let token = Draft::good().token_of(&service.certificate, &service.key, STAMPED);
        read_time_stamp_token(&token, STAMPED).expect("a time-stamp")
    }

    /// With the top as the anchor.
    pub(super) fn judge(&self, lists: &[&ListDraft<'_>], at: DateTime<Utc>) -> TimeStampVerdict {
        let lists: Vec<_> = lists.iter().map(|list| list.write()).collect();
        let data = RevocationData {
            lists: &lists,
            ..RevocationData::default()
        };
        let more = [self.middle.certificate.clone()];
        let anchors = [self.top.certificate.clone()];
        self.statement().judge(&more, &anchors, &data, at)
    }

    /// The same on 15 June with the two certificates for the middle, in both orders.
    pub(super) fn judge_with_twin(
        &self,
        twin: &Authority,
        lists: &[Vec<u8>],
        responses: &[Vec<u8>],
    ) -> [TimeStampVerdict; 2] {
        let data = RevocationData {
            lists,
            responses,
            longest_age: None,
        };
        let anchors = [self.top.certificate.clone()];
        [[&self.middle, twin], [twin, &self.middle]].map(|issuers| {
            let more = issuers.map(|issuer| issuer.certificate.clone());
            self.statement().judge(&more, &anchors, &data, june(15))
        })
    }
}

pub(super) fn not_for_lists(params: &mut CertificateParams) {
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign];
}

pub(super) fn undetermined(why: Undetermined) -> TimeStampVerdict {
    TimeStampVerdict::Undetermined(why)
}
