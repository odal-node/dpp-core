//! The written form of an actor identifier.

use serde_json::json;

use super::super::{ActorIdentifier, GlnAi, Icd};
use crate::identifier::Gln;

#[test]
fn each_scheme_is_written_in_its_own_form() {
    let gln = || Gln::parse("9506000134352").expect("a valid GLN");

    for (identifier, expected) in [
        (
            ActorIdentifier::iso6523(Icd::lei(), "529900T8BM49AURSDO55").expect("an LEI"),
            "0199:529900T8BM49AURSDO55",
        ),
        (
            ActorIdentifier::gs1(GlnAi::Party, gln()),
            "(417)9506000134352",
        ),
        (
            ActorIdentifier::gs1(GlnAi::Location, gln()),
            "(414)9506000134352",
        ),
    ] {
        assert_eq!(identifier.to_text().as_deref(), Some(expected));
    }
}

#[test]
fn an_identifier_this_build_cannot_check_is_not_written() {
    for document in [
        json!({ "scheme": "doi", "value": "10.1234/operator" }),
        json!({ "scheme": "gs1", "ai": "417", "gln": "9506000134350" }),
    ] {
        let identifier: ActorIdentifier = serde_json::from_value(document).expect("reads");

        assert_eq!(identifier.to_text(), None, "{identifier:?}");
    }
}
