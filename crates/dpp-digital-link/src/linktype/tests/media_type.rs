//! Link-type/media-type parsing, `Accept`-header q-values, and negotiation tests.

use super::super::*;
use dpp_domain::Disclosure;

const POINTS_2_AND_3: DisclosureSet =
    DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Conformity]);
const POINTS_2_AND_4: DisclosureSet =
    DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Individual]);

fn sample_descriptors() -> Vec<LinkDescriptor> {
    vec![
        LinkDescriptor {
            href: "https://id.example.com/dpp/12345/pip".into(),
            link_type: Gs1LinkType::ProductInformationPage,
            media_type: DppMediaType::Html,
            disclosure: Disclosure::Public,
            title: Some("Product Page".into()),
            language: Some("en".into()),
        },
        LinkDescriptor {
            href: "https://id.example.com/dpp/12345/data.json".into(),
            link_type: Gs1LinkType::DigitalProductPassport,
            media_type: DppMediaType::Json,
            disclosure: Disclosure::Public,
            title: Some("DPP Data (JSON)".into()),
            language: None,
        },
        LinkDescriptor {
            href: "https://id.example.com/dpp/12345/data.jsonld".into(),
            link_type: Gs1LinkType::DigitalProductPassport,
            media_type: DppMediaType::JsonLd,
            disclosure: Disclosure::Public,
            title: Some("DPP Data (JSON-LD)".into()),
            language: None,
        },
        LinkDescriptor {
            href: "https://id.example.com/dpp/12345/safety".into(),
            link_type: Gs1LinkType::SafetyInfo,
            media_type: DppMediaType::Json,
            disclosure: Disclosure::Restricted,
            title: Some("SVHC Substances".into()),
            language: None,
        },
        LinkDescriptor {
            href: "https://id.example.com/dpp/12345/compliance".into(),
            link_type: Gs1LinkType::CertificationInfo,
            media_type: DppMediaType::Json,
            disclosure: Disclosure::Conformity,
            title: Some("Full Compliance Report".into()),
            language: None,
        },
        LinkDescriptor {
            href: "https://id.example.com/dpp/12345/default".into(),
            link_type: Gs1LinkType::DefaultLink,
            media_type: DppMediaType::Html,
            disclosure: Disclosure::Public,
            title: Some("Default resource".into()),
            language: None,
        },
    ]
}

#[test]
fn negotiate_without_link_type_prefers_default_link() {
    let descs = sample_descriptors();
    let req = ResolutionRequest {
        link_type: None,
        media_type: None,
        classes: DisclosureSet::PUBLIC,
    };
    let result = negotiate(&descs, &req).unwrap();
    assert_eq!(result.link_type, Gs1LinkType::DefaultLink);
}

#[test]
fn negotiate_by_default_link_type() {
    let descs = sample_descriptors();
    let req = ResolutionRequest {
        link_type: Some(Gs1LinkType::DefaultLink),
        media_type: None,
        classes: DisclosureSet::PUBLIC,
    };
    let result = negotiate(&descs, &req).unwrap();
    assert_eq!(result.link_type, Gs1LinkType::DefaultLink);
}

#[test]
fn negotiate_by_link_type() {
    let descs = sample_descriptors();
    let req = ResolutionRequest {
        link_type: Some(Gs1LinkType::DigitalProductPassport),
        media_type: None,
        classes: DisclosureSet::PUBLIC,
    };
    let result = negotiate(&descs, &req).unwrap();
    assert_eq!(result.link_type, Gs1LinkType::DigitalProductPassport);
}

#[test]
fn negotiate_by_link_type_and_media_type() {
    let descs = sample_descriptors();
    let req = ResolutionRequest {
        link_type: Some(Gs1LinkType::DigitalProductPassport),
        media_type: Some(DppMediaType::JsonLd),
        classes: DisclosureSet::PUBLIC,
    };
    let result = negotiate(&descs, &req).unwrap();
    assert_eq!(result.media_type, DppMediaType::JsonLd);
}

#[test]
fn negotiate_filters_by_audience() {
    let descs = sample_descriptors();
    // Public caller cannot see Professional or Confidential resources
    let req = ResolutionRequest {
        link_type: Some(Gs1LinkType::SafetyInfo),
        media_type: None,
        classes: DisclosureSet::PUBLIC,
    };
    let result = negotiate(&descs, &req);
    assert!(result.is_none(), "public caller should not see safety info");
}

#[test]
fn negotiate_professional_sees_safety_info() {
    let descs = sample_descriptors();
    let req = ResolutionRequest {
        link_type: Some(Gs1LinkType::SafetyInfo),
        media_type: None,
        classes: POINTS_2_AND_4,
    };
    let result = negotiate(&descs, &req).unwrap();
    assert_eq!(result.link_type, Gs1LinkType::SafetyInfo);
}

#[test]
fn negotiate_confidential_sees_everything() {
    let descs = sample_descriptors();
    let req = ResolutionRequest {
        link_type: Some(Gs1LinkType::CertificationInfo),
        media_type: None,
        classes: POINTS_2_AND_3,
    };
    let result = negotiate(&descs, &req).unwrap();
    assert_eq!(result.link_type, Gs1LinkType::CertificationInfo);
}

#[test]
fn link_type_parse_shorthand() {
    assert_eq!(
        Gs1LinkType::parse("gs1:pip"),
        Gs1LinkType::ProductInformationPage
    );
    assert_eq!(
        Gs1LinkType::parse("gs1:dpp"),
        Gs1LinkType::DigitalProductPassport
    );
    assert_eq!(
        Gs1LinkType::parse("gs1:sustainabilityInfo"),
        Gs1LinkType::SustainabilityInfo
    );
}

#[test]
fn link_type_parse_full_uri() {
    assert_eq!(
        Gs1LinkType::parse("https://ref.gs1.org/voc/pip"),
        Gs1LinkType::ProductInformationPage
    );
}

/// GS1 Web Vocabulary namespace conformance: the canonical base is
/// `https://ref.gs1.org/voc/` (not `gs1.org/voc` or `www.gs1.org/voc`),
/// otherwise external GS1 link-type resolution breaks.
/// Source: GS1 Web Vocabulary (https://ref.gs1.org/voc/).
#[test]
fn gs1_uris_use_canonical_ref_namespace() {
    for lt in [
        Gs1LinkType::ProductInformationPage,
        Gs1LinkType::DigitalProductPassport,
        Gs1LinkType::SustainabilityInfo,
        Gs1LinkType::Traceability,
    ] {
        assert!(
            lt.as_gs1_uri().starts_with("https://ref.gs1.org/voc/"),
            "{lt:?} must use the canonical ref.gs1.org/voc namespace, got {}",
            lt.as_gs1_uri()
        );
    }
}

#[test]
fn link_type_parse_unknown() {
    let lt = Gs1LinkType::parse("https://example.com/custom");
    assert!(matches!(lt, Gs1LinkType::Custom(_)));
}

#[test]
fn link_type_round_trip_uri() {
    let lt = Gs1LinkType::DigitalProductPassport;
    let uri = lt.as_gs1_uri();
    let parsed = Gs1LinkType::parse(uri);
    assert_eq!(lt, parsed);
}

#[test]
fn media_type_parse() {
    assert_eq!(DppMediaType::parse("application/json"), DppMediaType::Json);
    assert_eq!(
        DppMediaType::parse("application/ld+json; charset=utf-8"),
        DppMediaType::JsonLd
    );
    assert_eq!(DppMediaType::parse("text/html"), DppMediaType::Html);
}

// ── from_accept_header (RFC 9110 q-value parsing) ───────────────────────

#[test]
fn accept_header_html_picks_html() {
    let req = ResolutionRequest::from_accept_header("text/html");
    assert_eq!(req.media_type, Some(DppMediaType::Html));
}

#[test]
fn accept_header_json_ld_picks_json_ld() {
    let req = ResolutionRequest::from_accept_header("application/ld+json");
    assert_eq!(req.media_type, Some(DppMediaType::JsonLd));
}

#[test]
fn accept_header_browser_wildcard_picks_html() {
    // Typical browser: text/html has q=1.0, */* has q=0.8 → html wins.
    let req = ResolutionRequest::from_accept_header(
        "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
    );
    assert_eq!(req.media_type, Some(DppMediaType::Html));
}

#[test]
fn accept_header_q_value_respected() {
    // text/html;q=0.1 loses to application/ld+json;q=0.9
    let req = ResolutionRequest::from_accept_header("text/html;q=0.1, application/ld+json;q=0.9");
    assert_eq!(req.media_type, Some(DppMediaType::JsonLd));
}

#[test]
fn accept_header_q_is_read_wherever_it_stands() {
    for header in [
        "text/html;level=1;q=0, application/json;q=0.5",
        "text/html; level=1; q=0.1, application/json;q=0.5",
        "text/html;Q=0.1, application/json;q=0.5",
        "text/html; q = 0.1, application/json;q=0.5",
    ] {
        let req = ResolutionRequest::from_accept_header(header);
        assert_eq!(req.media_type, Some(DppMediaType::Json), "{header}");
    }
}

/// The header comes from whoever asks. A `NaN` among many entries once left them
/// without an order, and sorting them panicked.
#[test]
fn accept_header_with_a_q_that_is_no_weight_is_read() {
    for entries in 1..200u32 {
        let header: Vec<String> = (0..entries)
            .map(|i| match (i * 7919 + entries) % 3 {
                0 => format!("a/{i};q=NaN"),
                _ => format!("a/{i};q=0.{}1", i * 7919 % 1000),
            })
            .collect();
        let req = ResolutionRequest::from_accept_header(&header.join(","));
        assert!(req.media_type.is_some());
    }
    for q in ["NaN", "inf", "-1", "2", "", "x"] {
        let header = format!("text/html;q={q}, application/json;q=0.9");
        let req = ResolutionRequest::from_accept_header(&header);
        assert_eq!(req.media_type, Some(DppMediaType::Html), "q={q} is no q");
    }
}

#[test]
fn a_media_type_is_read_in_either_case() {
    let req = ResolutionRequest::from_accept_header("Application/JSON");
    assert_eq!(req.media_type, Some(DppMediaType::Json));
    assert_eq!(
        DppMediaType::parse("Image/PNG"),
        DppMediaType::parse("image/png")
    );
}

/// `Custom` is public and read back as it was written, so a descriptor can hold any spelling.
#[test]
fn a_descriptor_is_found_in_whichever_case_it_was_written() {
    for custom in ["Image/PNG", "image/png", "IMAGE/PNG"] {
        let mut descs = sample_descriptors();
        descs[2].media_type = DppMediaType::Custom(custom.to_owned());
        for accept in ["Image/PNG", "image/png"] {
            let mut req = ResolutionRequest::from_accept_header(accept);
            req.link_type = Some(Gs1LinkType::DigitalProductPassport);
            let found = negotiate(&descs, &req).expect("a passport link");
            assert_eq!(found.media_type.as_mime(), custom, "Accept: {accept}");
        }
    }
}

/// RFC 9110 §5.6.6 lets a parameter's value be a quoted string, and a `;`, a `,` or a `q=`
/// inside the quotes is text.
#[test]
fn a_quoted_parameter_value_is_not_taken_apart() {
    for (accept, expected) in [
        (
            r#"application/ld+json;profile="https://example.org/p;q=0;v=1", application/json;q=0.5"#,
            DppMediaType::JsonLd,
        ),
        (
            r#"application/ld+json;profile="a,b";q=0.4, application/json;q=0.5"#,
            DppMediaType::Json,
        ),
        (
            r#"application/ld+json;profile="a\";q=0";q=0.9, application/json;q=0.5"#,
            DppMediaType::JsonLd,
        ),
        // The escaped quote does not close the value, so the comma after it is text.
        (
            r#"application/ld+json;profile="a\", b";q=0.2, application/json;q=0.5"#,
            DppMediaType::Json,
        ),
        // Outside quotes a backslash escapes nothing, so the comma after it separates.
        (r"text/html;q=0.1;v=\,application/json", DppMediaType::Json),
        // Never closed: the rest of the header is the value.
        (
            r#"application/ld+json;profile="a;q=0, application/json;q=0.5"#,
            DppMediaType::JsonLd,
        ),
    ] {
        let req = ResolutionRequest::from_accept_header(accept);
        assert_eq!(req.media_type, Some(expected), "{accept}");
    }
}

#[test]
fn accept_header_wildcard_only_returns_none() {
    let req = ResolutionRequest::from_accept_header("*/*");
    assert_eq!(req.media_type, None);
}

/// RFC 9110 §12.4.2: a weight of 0 means "not acceptable", so it is never the answer.
#[test]
fn accept_header_with_a_weight_of_zero_is_not_an_answer() {
    let req = ResolutionRequest::from_accept_header("application/json;q=0");
    assert_eq!(req.media_type, None);
}

#[test]
fn accept_header_empty_returns_none() {
    let req = ResolutionRequest::from_accept_header("");
    assert_eq!(req.media_type, None);
}

#[test]
fn empty_descriptors_returns_none() {
    let req = ResolutionRequest {
        link_type: None,
        media_type: None,
        classes: DisclosureSet::PUBLIC,
    };
    assert!(negotiate(&[], &req).is_none());
}
