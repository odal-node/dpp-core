#![no_main]
//! Fuzz GS1 element strings received from scanner input, including FNC1 separators.
//! Property: parsing never panics, and parsed GTIN, batch, and serial values survive
//! conversion to and reparsing from a Digital Link URI.

use dpp_digital_link::{DigitalLink, ElementString};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(element_string) = ElementString::parse(input) else {
        return;
    };
    let Ok(link) = element_string.to_digital_link("https://id.example") else {
        return;
    };

    let built = link.build();
    let reparsed = DigitalLink::parse(&built)
        .unwrap_or_else(|error| panic!("built URI {built:?} did not parse: {error}"));
    assert_eq!(reparsed.gtin(), element_string.gtin.as_ref(), "{input:?}");
    assert_eq!(
        reparsed.batch(),
        element_string.batch.as_deref(),
        "{input:?}"
    );
    assert_eq!(
        reparsed.serial(),
        element_string.serial.as_deref(),
        "{input:?}"
    );
});
