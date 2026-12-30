#![no_main]
//! An HTTP `Accept` header, and the link a resolver picks for it.
//! Properties: the media type read from the header is one the header names, with the highest
//! `q` above zero of those it names in full; and the link chosen is of the requested type,
//! is one the caller may see, and is of the requested media type when such a link exists.
//!
//! The first three bytes pick what the caller may see, the requested link type and the links on offer.
//! The rest is the header.

use dpp_digital_link::{DppMediaType, Gs1LinkType, LinkDescriptor, ResolutionRequest, negotiate};
use dpp_domain::{Disclosure, DisclosureSet};
use libfuzzer_sys::fuzz_target;

const LINK_TYPES: [&str; 4] = ["gs1:defaultLink", "gs1:pip", "gs1:dpp", "example:other"];
const MEDIA_TYPES: [&str; 4] = [
    "application/json",
    "application/ld+json",
    "text/html",
    "Application/Vnd.Example",
];
const CLASSES: [Disclosure; 4] = [
    Disclosure::Public,
    Disclosure::Restricted,
    Disclosure::Conformity,
    Disclosure::Individual,
];

/// Every media range of a header with no quoted strings in it, with its weight.
fn ranges(accept: &str) -> Vec<(String, f32)> {
    accept
        .split(',')
        .filter_map(|range| {
            let mut parts = range.split(';');
            let name = parts.next()?.trim().to_ascii_lowercase();
            let weight = parts
                .filter_map(|parameter| parameter.split_once('='))
                .find(|(name, _)| name.trim().eq_ignore_ascii_case("q"))
                .and_then(|(_, weight)| weight.trim().parse().ok())
                .filter(|weight| (0.0..=1.0).contains(weight))
                .unwrap_or(1.0);
            (!name.is_empty()).then_some((name, weight))
        })
        .collect()
}

fn assert_media_type(accept: &str, chosen: Option<&DppMediaType>) {
    if let Some(chosen) = chosen {
        let name = chosen.as_mime();
        assert!(
            accept.to_ascii_lowercase().contains(name) && !name.contains('*'),
            "{name:?} is not a type {accept:?} names in full"
        );
        assert_eq!(
            &DppMediaType::parse(name),
            chosen,
            "{name:?} reads back as another"
        );
    }
    // Quoted strings may hold the separators, so the plain split above does not read them.
    if accept.contains('"') {
        return;
    }
    let named: Vec<_> = ranges(accept)
        .into_iter()
        .filter(|(name, weight)| *weight > 0.0 && !name.contains('*'))
        .collect();
    let best = named.iter().map(|(_, weight)| *weight).fold(0.0, f32::max);
    match chosen {
        None => assert!(named.is_empty(), "nothing is chosen from {accept:?}"),
        Some(chosen) => assert!(
            named
                .iter()
                .any(|(name, weight)| name == chosen.as_mime() && *weight == best),
            "{chosen:?} does not have the highest weight in {accept:?}"
        ),
    }
}

fuzz_target!(|data: &[u8]| {
    let [set, link_type, offer, accept @ ..] = data else {
        return;
    };
    let Ok(accept) = std::str::from_utf8(accept) else {
        return;
    };
    let mut request = ResolutionRequest::from_accept_header(accept);
    assert_media_type(accept, request.media_type.as_ref());

    request.classes = [
        DisclosureSet::PUBLIC,
        DisclosureSet::of(&[Disclosure::Restricted]),
        DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Individual]),
        DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Conformity]),
    ][usize::from(set % 4)];
    request.link_type = LINK_TYPES
        .get(usize::from(link_type % 5))
        .map(|name| Gs1LinkType::parse(name));
    let links: Vec<LinkDescriptor> = (0..usize::from(offer % 9))
        .map(|n| {
            let pick = n * usize::from(offer / 9 + 1);
            LinkDescriptor {
                href: format!("https://id.example/{n}"),
                link_type: Gs1LinkType::parse(LINK_TYPES[pick % 4]),
                media_type: match MEDIA_TYPES[(pick / 2) % 4] {
                    // As its author wrote it, which `parse` would put in lower case.
                    other @ "Application/Vnd.Example" => DppMediaType::Custom(other.to_owned()),
                    known => DppMediaType::parse(known),
                },
                disclosure: CLASSES[(pick / 3) % 4],
                title: None,
                language: None,
            }
        })
        .collect();

    let fits = |link: &&LinkDescriptor| {
        request.classes.contains(link.disclosure)
            && request
                .link_type
                .as_ref()
                .is_none_or(|wanted| *wanted == link.link_type)
    };
    let Some(chosen) = negotiate(&links, &request) else {
        assert!(
            !links.iter().any(|link| fits(&link)),
            "a fitting link is not offered"
        );
        return;
    };
    assert!(fits(&chosen), "{chosen:?} does not fit {request:?}");
    if let Some(wanted) = &request.media_type {
        let is_wanted = |link: &LinkDescriptor| {
            link.media_type
                .as_mime()
                .eq_ignore_ascii_case(wanted.as_mime())
        };
        assert!(
            is_wanted(chosen)
                || !links.iter().any(|link| fits(&link)
                    && link.link_type == chosen.link_type
                    && is_wanted(link)),
            "a link of the requested media type is passed over for {chosen:?}"
        );
    }
});
