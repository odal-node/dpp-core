//! Why a `did:web` DID has no document URL.

/// A `did:web` DID that [`did_web_document_url`](super::did_web_document_url)
/// refuses, and which rule of the method it breaks.
///
/// Every variant is a refusal of the DID itself. None says that a fetch failed:
/// the function does no I/O.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DidWebUrlError {
    /// The text does not begin with the lowercase prefix `did:web:`. A DID of
    /// another method, a DID URL's own prefix in capitals, and a URL all land here.
    #[error("not a did:web DID: it must begin with the lowercase prefix `did:web:`")]
    NotDidWeb,
    /// There is no host: the identifier is empty, or its first segment is.
    #[error("the DID names no host")]
    MissingHost,
    /// A character outside DID Core's identifier alphabet (letters, digits, `.`,
    /// `-`, `_`, `:` and `%`). `/`, `?` and `#` begin a DID URL's own components,
    /// and Unicode and `@` have no place in a DID.
    #[error("character {0:?} is not allowed in a DID's method-specific identifier")]
    DisallowedCharacter(char),
    /// A `%` escape other than the colon before a port (`%3A`), or one in a path
    /// segment. The method percent-encodes the port's colon and nothing else, so
    /// any other escape could hide a `/`, a `..` or a different host from a reader
    /// who does not decode it.
    #[error("a percent escape is only allowed for the colon before a port (%3A)")]
    UnexpectedPercentEncoding,
    /// The host is not a fully qualified domain name: an empty label, a label
    /// of more than 63 characters, a label that starts or ends with `-`, a
    /// character outside letters, digits and `-`, or a name over 253 characters.
    #[error("the host is not a valid domain name")]
    InvalidHost,
    /// The host is an IP address, or a name a URL parser reads as one: the method
    /// says the identifier "MUST NOT include IP addresses". A final label that is
    /// all digits (`127.0.0.1`, `127.1`, `2130706433`) or hexadecimal
    /// (`0x7f.1`) is refused for that reason, since no domain name ends in one.
    #[error("the host is an IP address, which a did:web identifier must not be")]
    IpAddress,
    /// The port is empty, not decimal digits, zero, or above 65535, or a second
    /// escaped colon follows it.
    #[error("the port is not a number from 1 to 65535")]
    InvalidPort,
    /// A path segment is empty (`did:web:host::a`, or a trailing colon), which
    /// would give a URL path with `//` in it.
    #[error("a path segment is empty")]
    EmptyPathSegment,
    /// A path segment is `.` or `..`, which a client would resolve away from the
    /// path the DID names.
    #[error("a path segment is `.` or `..`")]
    DotPathSegment,
}
