#![no_main]
//! Fuzz the GS1 Digital Link URI parser — the byte frontier a scanned QR reaches.
//! Property: parsing never panics, and accepted links round-trip through `build`
//! as a fixed point with the same primary key and qualifiers.

use dpp_digital_link::DigitalLink;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        if let Ok(link) = DigitalLink::parse(s) {
            let built = link.build();
            let reparsed = DigitalLink::parse(&built)
                .unwrap_or_else(|error| panic!("built URI {built:?} did not parse: {error}"));
            assert_eq!(reparsed.primary_key, link.primary_key, "{s:?}");
            assert_eq!(reparsed.qualifiers, link.qualifiers, "{s:?}");
            assert_eq!(reparsed.build(), built, "{s:?}");
        }
    }
});
