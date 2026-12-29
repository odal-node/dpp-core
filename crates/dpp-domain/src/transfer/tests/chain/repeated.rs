//! A transfer that is in the chain already is not taken a second time.

use super::super::super::{TransferChain, TransferError};
use super::super::chain::validity::{append_completed, operator, refused, to_json};
use crate::passport::PassportId;

/// The product goes from A to B and back, so A is the operator again. A's first hand-over is still
/// signed, and B may not use it a second time.
#[test]
fn a_transfer_that_was_used_once_is_not_used_again() {
    let pid = PassportId::new();
    let (a, b) = (operator("did:web:a.example"), operator("did:web:b.example"));
    let mut chain = TransferChain::new(pid, a.clone());
    append_completed(&mut chain, &b);
    append_completed(&mut chain, &a);
    let used = chain.records()[0].clone();
    let before = to_json(&chain);
    let expected = TransferError::RepeatedTransfer {
        transfer_id: used.transfer_id,
    };

    let mut signed_again = used.clone();
    signed_again.completed_at = None;
    signed_again.node_acceptance_attestation = None;
    for replayed in [used.clone(), signed_again] {
        let refusal = chain.initiate_transfer(replayed).unwrap_err();
        assert_eq!(refusal, expected);
        assert_eq!(to_json(&chain), before);
    }

    let mut value = to_json(&chain);
    let first = value["transfers"][0].clone();
    value["transfers"].as_array_mut().unwrap().push(first);
    let message = refused(value);
    assert!(message.contains("record 2"), "{message}");
    assert!(message.contains(&expected.to_string()), "{message}");

    // A new hand-over between the same two is one of its own.
    append_completed(&mut chain, &b);
    assert_eq!(chain.current_operator().did, b.did);
}
