//! [`RegistryEndpoint`] configuration, [`RegistryAuthority`], and the resource
//! paths beneath a base URL.
//!
//! # Where these paths come from
//!
//! The Commission published *DPP Registry – OpenAPI Specifications* on
//! 18 December 2026: the *DPP Registry Service API* 2.0.0 and the *DPP Activity
//! Dashboard Service API* 2.0.0, with a file of common components. Every route
//! and header they give is taken from them and marked
//! [`Published`](crate::RegistryBasis::Published).
//!
//! They require a bearer token and leave how one is obtained to the *DPP
//! Registry Service Account Technical Integration Guide*, published on the same
//! day, which gives the token endpoint. No document gives a transfer route, so
//! that constant is ours and marked [`Assumed`](crate::RegistryBasis::Assumed).
//!
//! The API sits under `/api/v1` and the dashboard under `/dashboard/api/v1` on
//! `reg.product-passport.ec.europa.eu`, with `reg.acc.…` as the test
//! environment. That is not the published `registry.…` address, which serves the
//! web interface.

mod routes;

pub use routes::*;
