//! Link negotiation must not serve a representation above the requester's audience.

use dpp_digital_link::{DppMediaType, Gs1LinkType, LinkDescriptor, ResolutionRequest, negotiate};
use dpp_domain::{Audience, Disclosure};
use proptest::prelude::*;

const LINK_TYPES: [Gs1LinkType; 6] = [
    Gs1LinkType::ProductInformationPage,
    Gs1LinkType::SustainabilityInfo,
    Gs1LinkType::RecyclingInfo,
    Gs1LinkType::CertificationInfo,
    Gs1LinkType::Instructions,
    Gs1LinkType::Traceability,
];
const MEDIA_TYPES: [DppMediaType; 4] = [
    DppMediaType::Json,
    DppMediaType::JsonLd,
    DppMediaType::Html,
    DppMediaType::Pdf,
];
const DISCLOSURES: [Disclosure; 4] = [
    Disclosure::Public,
    Disclosure::Restricted,
    Disclosure::Conformity,
    Disclosure::Individual,
];

fn audience_from(index: u8) -> Audience {
    match index % 3 {
        0 => Audience::Public,
        1 => Audience::Authority,
        _ => Audience::LegitimateInterest,
    }
}

fn link_type_from(index: u8) -> Gs1LinkType {
    LINK_TYPES[usize::from(index) % LINK_TYPES.len()].clone()
}

fn linkset(length: usize, offset: u8) -> Vec<LinkDescriptor> {
    (0..length)
        .map(|index| LinkDescriptor {
            href: format!("https://id.example/{index}"),
            link_type: LINK_TYPES[index % LINK_TYPES.len()].clone(),
            media_type: MEDIA_TYPES[index % MEDIA_TYPES.len()].clone(),
            disclosure: DISCLOSURES[(index + usize::from(offset)) % DISCLOSURES.len()],
            title: None,
            language: None,
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn negotiation_respects_audience_and_requested_type(
        accept in any::<String>(),
        audience_index in 0u8..=2,
        link_count in 0usize..=12,
        offset in 0u8..=3,
        requested_index in prop::option::of(0u8..=5),
    ) {
        let audience = audience_from(audience_index);
        let mut request = ResolutionRequest::from_accept_header(&accept);
        request.audience = Some(audience);
        if let Some(index) = requested_index {
            request.link_type = Some(link_type_from(index));
        }
        let links = linkset(link_count, offset);

        if let Some(descriptor) = negotiate(&links, &request) {
            prop_assert!(audience.may_see(descriptor.disclosure));
            if let Some(requested) = &request.link_type {
                prop_assert_eq!(&descriptor.link_type, requested);
            }
        }
    }
}
