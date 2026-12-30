//! The input of a clear-JSON archive time-stamp, recomputed without the builder.
//!
//! No external validator can judge it: DSS 6.5.2 does not canonicalize the `etsiU` array
//! (see `EtsiUEncoding::ClearJson`). `archive_timestamp.rs` pins the bytes against a string
//! written beside the builder. This rebuilds them from the serialized signature alone and a
//! second RFC 8785 implementation, following ETSI TS 119 182-1 clause 5.3.6.2.3: the
//! payload, the protected header and the signature segments, then each component before the
//! `arcTst`, canonicalized and concatenated.

use std::cell::RefCell;

use serde_json::Value;

use super::super::*;
use super::archive_timestamp::{TestAuthority, b_lt_signature};

/// What a validator hashes for the `arcTst` at `archive_index` of the serialized `jws`.
fn imprint_input_before(jws: &Value, archive_index: usize) -> Vec<u8> {
    let segment = |name: &str| jws[name].as_str().expect("a JWS segment").to_owned();
    let mut input = format!(
        "{}.{}.{}.",
        segment("payload"),
        segment("protected"),
        segment("signature")
    )
    .into_bytes();
    let components = jws["header"]["etsiU"].as_array().expect("etsiU");
    for component in &components[..archive_index] {
        input.extend(
            serde_json_canonicalizer::to_vec(component).expect("a component canonicalizes"),
        );
    }
    input
}

fn archive_indices(jws: &Value) -> Vec<usize> {
    jws["header"]["etsiU"]
        .as_array()
        .expect("etsiU")
        .iter()
        .enumerate()
        .filter(|(_, component)| component.get("arcTst").is_some())
        .map(|(index, _)| index)
        .collect()
}

#[test]
fn the_archive_input_is_what_an_independent_canonicalizer_makes_of_the_signature() {
    let authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let archived = b_lt_signature(b"payload")
        .add_archive_timestamp(&authority)
        .expect("the archive token is issued");
    let jws: Value = serde_json::from_str(archived.as_str()).expect("flattened JWS JSON");
    let indices = archive_indices(&jws);

    assert_eq!(indices.len(), 1);
    assert_eq!(
        authority.inputs.borrow()[0],
        imprint_input_before(&jws, indices[0])
    );
}

#[test]
fn a_renewal_input_covers_everything_before_it_including_the_first_archive_time_stamp() {
    let authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let renewed = b_lt_signature(b"payload")
        .add_archive_timestamp(&authority)
        .expect("the first archive token is issued")
        .renew_archive_timestamp(
            JadesValidationValues {
                ocsp_responses: vec![vec![0x30, 0x01, 0x06]],
                ..JadesValidationValues::default()
            },
            &authority,
        )
        .expect("the later archive token is issued");
    let jws: Value = serde_json::from_str(renewed.as_str()).expect("flattened JWS JSON");
    let indices = archive_indices(&jws);

    assert_eq!(indices.len(), 2);
    let inputs = authority.inputs.borrow();
    for (input, archive_index) in inputs.iter().zip(indices) {
        assert_eq!(*input, imprint_input_before(&jws, archive_index));
    }
}
