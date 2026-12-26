//! EN 18219:2026 clause 5 identifier syntax, for the two tiers that check it,
//! the GS1 modulo-10 check digit of the fixed-length GS1 keys, and the GS1 AI 10
//! batch and AI 21 serial a passport's data carrier prints.
//!
//! 🚨 **One home on purpose.** These predicates lived only in
//! `dpp_domain::identifier::ProductIdentifier`, and the plugin SDK grew its own
//! copy when the product-group payloads moved to `productIdentifier`. The copies
//! disagreed: the SDK accepted `https:///p/1` and `did:web: ` because it tested
//! a prefix and a non-empty remainder, while the domain tested the authority and
//! the W3C grammar. A plugin is the *first* thing to see product group data, so
//! the weaker of the two copies was the one on the outside.
//!
//! Kept dependency-free and `no_std` so the Wasm guest SDK can call the same
//! code the host does, rather than a second reading of the same clause.

// LAYOUT-DEVIATION(rule 15): the rule counts users inside one crate. This module's two users
// are `dpp-domain` and `dpp-plugin-sdk`, and neither depends on the other, so the sharing is
// real and has no sibling here to count.
// LAYOUT-DEVIATION(rule 1): the four types are how the four checks of this file refuse. Each
// is a plain enum with no `impl`, read beside the check that returns it.

/// The DID methods EN 18219 scheme 3 names.
///
/// The standard describes scheme 3 as Decentralized Identifiers and names these
/// three as the admissible methods, `did:web` being the lightweight non-DLT
/// option. Closed rather than open because an identifier exists to be followed:
/// a method no reader can resolve identifies nothing, and accepting one would
/// let a passport be created that is unreachable by design.
pub const DID_METHODS: [&str; 3] = ["web", "ethr", "ebsi"];

/// Why a candidate scheme 3 value is not an admissible DID.
///
/// Three variants rather than a `bool` because the callers report differently:
/// the domain has an error type per case, and a plugin turns them into one
/// field message. Neither should have to re-derive which case it hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DidRejection<'a> {
    /// Not `did:<method>:<method-specific-id>`, or the id breaks the W3C DID
    /// v1.0 clause 3.1 grammar.
    Malformed,
    /// Well-formed, but the method is outside the closed set clause 5 names.
    /// Carries the method as read, so a caller naming it in an error does not
    /// have to take the value apart a second time.
    UnsupportedMethod(&'a str),
    /// A named method with nothing after it — `did:web:` identifies no one.
    EmptyMethodId,
}

/// Why a candidate scheme 2 value is not an admissible identification link.
///
/// Three variants rather than a `bool` because two of the rejections have a
/// remedy the caller should name, and the remedies differ: a character outside
/// printable ASCII is percent-encoded, while a host is written in its ASCII
/// (punycode) form. Neither is done for the caller. The identifier that is stored
/// has to be the one that is printed, so a link is refused rather than rewritten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebUrlRejection {
    /// Not `http://` or `https://` followed by a host, or it contains
    /// whitespace.
    NotAnAbsoluteWebUrl,
    /// A character outside ASCII in the host, the first one met. A host is
    /// written in its ASCII (punycode) form, `xn--…`, and never in Unicode.
    NonAsciiHost(char),
    /// A character outside printable ASCII anywhere else in the link, the first
    /// one met: a non-ASCII character in the path, the query, the fragment or
    /// the user information, or an ASCII control character. It is
    /// percent-encoded.
    NotPrintableAscii(char),
}

/// An absolute `http`/`https` URL with a host, written in printable ASCII, as
/// EN 18219 scheme 2 requires.
///
/// 🚨 The authority ends at the first `/`, `?` or `#` — it is not simply
/// "whatever follows the scheme". `https:///p/1` and `https://?q` each leave a
/// non-empty remainder and no host whatsoever, so testing that remainder for
/// emptiness accepted two values nothing can resolve.
///
/// 🚨 **Printable ASCII, not just a URL.** EN 18219:2026 clause 4.3.2 makes a unique
/// identifier a string of ISO/IEC 646 characters and, used as a URI, RFC 3986
/// with everything but the unreserved characters percent-encoded. A link with a
/// raw `ü` in its path is not such a string, and it lets one link be stored under
/// two spellings, raw and percent-encoded, as if they were two identifiers. So the
/// first character outside `!`..=`~` is refused, and the remedy is named. It is
/// not converted: what is stored must be what is printed.
///
/// The scheme is the canonical lower-case `http` or `https`, because an
/// identifier is compared as a string by its readers and any other spelling
/// would never match. A URL that is only followed takes the scheme in any letter
/// case: see [`check_web_locator`].
///
/// This is a shape check, not a conformance claim: scheme 2's format is
/// specified by EN IEC 61406-1/-2 and those rules are **not** applied here. Nor
/// is the rest of RFC 3986: an ASCII character that RFC 3986 does not allow
/// unencoded, such as `<` or `|`, is not refused.
///
/// # Errors
///
/// [`WebUrlRejection`], naming the first rule the value breaks. Whitespace and a
/// missing host, including one left empty by user information (`https://@/x`) or
/// by a port (`https://:443/x`), are [`WebUrlRejection::NotAnAbsoluteWebUrl`],
/// decided before any character is looked at.
pub fn check_web_url(url: &str) -> Result<(), WebUrlRejection> {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return Err(WebUrlRejection::NotAnAbsoluteWebUrl);
    };
    check_after_scheme(url, url.len() - rest.len())
}

/// An absolute `http`/`https` URL that is followed and never compared, with the
/// scheme in any letter case, written in printable ASCII.
///
/// There are two kinds of URL. A *locator* is opened, so RFC 3986 section 3.1
/// has an implementation accept `HTTPS` as it accepts `https`; this is the check
/// for one, such as a manufacturer's website. An *identifier* is compared as a
/// string by its readers, and a scheme spelled any other way would never match,
/// so it keeps the canonical lower-case form: see [`check_web_url`].
///
/// Past the scheme the rules are exactly those of [`check_web_url`], and a
/// rejection names the same character it would for the lower-cased link. The
/// value is not converted: a locator is stored as it was written.
///
/// # Errors
///
/// [`WebUrlRejection`], as for [`check_web_url`].
pub fn check_web_locator(url: &str) -> Result<(), WebUrlRejection> {
    let scheme_len = ["https://", "http://"]
        .into_iter()
        .find(|scheme| {
            url.as_bytes()
                .get(..scheme.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(scheme.as_bytes()))
        })
        .ok_or(WebUrlRejection::NotAnAbsoluteWebUrl)?
        .len();
    check_after_scheme(url, scheme_len)
}

/// Whether `url` is an absolute `http`/`https` URL with a host, in printable
/// ASCII, the scheme in any letter case. See [`check_web_locator`], which says
/// which rule a value breaks.
#[must_use]
pub fn is_absolute_web_locator(url: &str) -> bool {
    check_web_locator(url).is_ok()
}

/// Everything [`check_web_url`] and [`check_web_locator`] share: the authority,
/// the host and the characters, once `scheme_len` bytes of `://`-terminated
/// ASCII scheme have been read. Kept as one body so the two cannot drift apart.
#[allow(
    clippy::string_slice,
    reason = "the scheme is ASCII, and each other cut is beside an `@`, a `]` or a `:` that was found"
)]
fn check_after_scheme(url: &str, scheme_len: usize) -> Result<(), WebUrlRejection> {
    let rest = &url[scheme_len..];
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || url.contains(|c: char| c.is_ascii_whitespace()) {
        return Err(WebUrlRejection::NotAnAbsoluteWebUrl);
    }

    // The host is what follows the last `@` of the authority; the user
    // information before it is percent-encoded like the rest, not punycoded.
    let host_offset = authority.rfind('@').map_or(0, |at| at + 1);
    let host_start = scheme_len + host_offset;
    let host_end = scheme_len + authority.len();

    // 🚨 An authority is not a host: `@` and `:443` each make one with nothing
    // to resolve. A bracketed IPv6 literal keeps its colons; any other host
    // loses its trailing `:port`.
    let host_and_port = &authority[host_offset..];
    let host = if host_and_port.starts_with('[') {
        host_and_port
            .find(']')
            .map_or(host_and_port, |close| &host_and_port[..=close])
    } else {
        host_and_port
            .rfind(':')
            .map_or(host_and_port, |colon| &host_and_port[..colon])
    };
    if host.is_empty() {
        return Err(WebUrlRejection::NotAnAbsoluteWebUrl);
    }

    match url.char_indices().find(|(_, c)| !c.is_ascii_graphic()) {
        None => Ok(()),
        Some((at, c)) if !c.is_ascii() && (host_start..host_end).contains(&at) => {
            Err(WebUrlRejection::NonAsciiHost(c))
        }
        Some((_, c)) => Err(WebUrlRejection::NotPrintableAscii(c)),
    }
}

/// Whether `url` is an absolute `http`/`https` URL with a host, in printable
/// ASCII. See [`check_web_url`], which says which rule a value breaks.
#[must_use]
pub fn is_absolute_web_url(url: &str) -> bool {
    check_web_url(url).is_ok()
}

/// A DID under one of the methods [`DID_METHODS`] names.
///
/// # Errors
///
/// [`DidRejection`], naming which of the three ways the value failed.
pub fn check_did(did: &str) -> Result<(), DidRejection<'_>> {
    let rest = did.strip_prefix("did:").ok_or(DidRejection::Malformed)?;
    let (method, method_id) = rest.split_once(':').ok_or(DidRejection::Malformed)?;
    if !DID_METHODS.contains(&method) {
        return Err(DidRejection::UnsupportedMethod(method));
    }
    if method_id.is_empty() {
        return Err(DidRejection::EmptyMethodId);
    }
    if !is_method_specific_id(method_id) {
        return Err(DidRejection::Malformed);
    }
    Ok(())
}

/// A Legal Entity Identifier: ISO 17442, twenty upper-case alphanumeric
/// characters whose last two are an ISO 7064 MOD 97-10 check.
///
/// Letters map `A` to 10 and `Z` to 35, and the value streamed through mod 97
/// must equal 1. A lower-case letter is refused, not folded: the identifier that
/// is stored has to be the one that is printed.
///
/// One home on purpose, like the checks above: the registry's operator
/// identifier and the typed EN 18219 clause 6 identifier both ask whether a value
/// is an LEI, and two copies of a checksum are how two tiers come to disagree.
#[must_use]
pub fn is_valid_lei(s: &str) -> bool {
    if s.len() != 20
        || !s
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        return false;
    }
    let mut rem: u32 = 0;
    for b in s.bytes() {
        let v = if b.is_ascii_digit() {
            u32::from(b - b'0')
        } else {
            u32::from(b - b'A') + 10
        };
        // A letter contributes two decimal positions (10–35); a digit one.
        rem = if v >= 10 {
            (rem * 100 + v) % 97
        } else {
            (rem * 10 + v) % 97
        };
    }
    rem == 1
}

/// A D-U-N-S number: exactly nine ASCII digits.
///
/// A shape check. Whether the number is assigned is Dun & Bradstreet's to say.
#[must_use]
pub fn is_duns(s: &str) -> bool {
    s.len() == 9 && s.bytes().all(|b| b.is_ascii_digit())
}

/// The GS1 modulo-10 check digit of the *data* digits of a GS1 key.
///
/// Shared by GTIN-14, GLN-13 and the other fixed-length numeric GS1 keys. The
/// rightmost data digit carries weight 3, then alternating 1, 3, … leftward (the
/// canonical GS1 rule). `data_digits` holds values 0–9 and excludes the trailing
/// check digit.
#[must_use]
pub fn gs1_check_digit(data_digits: &[u8]) -> u8 {
    weighted_check_digit(data_digits.iter().copied())
}

/// Why a candidate fixed-length GS1 key is refused.
///
/// Two variants rather than a `bool` because the callers report differently: the
/// domain has an error per key type that carries both digits, and a plugin turns
/// the two cases into two field messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gs1KeyRejection {
    /// Not exactly the key's length in ASCII digits.
    InvalidFormat,
    /// The right length and all digits, but the last digit is not the check digit
    /// of the others.
    InvalidCheckDigit {
        /// The check digit the data digits call for.
        expected: u8,
        /// The last digit the value carries.
        actual: u8,
    },
}

/// A fixed-length numeric GS1 key: exactly `len` ASCII digits, the last of which
/// is the [`gs1_check_digit`] of the others. A GTIN-14 is `len = 14`, a GLN is
/// `len = 13`.
///
/// One home on purpose, like the checks above. `dpp-domain`'s `Gtin` and `Gln`
/// and the plugin SDK's GTIN checks all call this; the SDK used to carry its own
/// copy of the arithmetic, which agreed with this one with nothing to keep it so.
///
/// Nothing is padded here: a caller that accepts GTIN-8, -12 or -13 pads the value
/// to 14 digits before it asks.
///
/// # Errors
///
/// [`Gs1KeyRejection::InvalidFormat`] for any other length, `len = 0` included,
/// or a character that is not an ASCII digit, decided before the check digit is
/// computed; otherwise [`Gs1KeyRejection::InvalidCheckDigit`].
pub fn check_gs1_key(value: &str, len: usize) -> Result<(), Gs1KeyRejection> {
    let bytes = value.as_bytes();
    if bytes.len() != len || !bytes.iter().all(u8::is_ascii_digit) {
        return Err(Gs1KeyRejection::InvalidFormat);
    }
    let Some((&last, data)) = bytes.split_last() else {
        return Err(Gs1KeyRejection::InvalidFormat);
    };
    let expected = weighted_check_digit(data.iter().map(|b| b - b'0'));
    let actual = last - b'0';
    if actual != expected {
        return Err(Gs1KeyRejection::InvalidCheckDigit { expected, actual });
    }
    Ok(())
}

/// `(10 − Σ wᵢ·dᵢ mod 10) mod 10`, with weights 3, 1, 3, … from the rightmost
/// digit leftward.
fn weighted_check_digit(digits: impl DoubleEndedIterator<Item = u8>) -> u8 {
    let sum: u32 = digits
        .rev()
        .enumerate()
        .map(|(i, d)| u32::from(d) * if i % 2 == 0 { 3 } else { 1 })
        .sum();
    ((10 - (sum % 10)) % 10) as u8
}

/// The most characters a GS1 AI 21 serial number may carry.
///
/// GS1's Barcode Syntax Dictionary specifies AI 21 as `X..20`: one to twenty
/// characters of CSET 82. That dictionary is vendored by `dpp-digital-link`,
/// which this crate cannot depend on, so the number is restated here and a
/// cross-crate test holds it against the dictionary's own entry.
pub const MAX_GS1_SERIAL_CHARS: usize = 20;

/// The most characters a GS1 AI 10 batch or lot number may carry.
///
/// AI 10 is `X..20` in the same dictionary — the same rule as AI 21, restated
/// under its own name because the two are separate entries that GS1 could
/// change apart. The same cross-crate test holds it against the dictionary.
pub const MAX_GS1_LOT_CHARS: usize = 20;

/// Why a candidate AI 10 or AI 21 value cannot be printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gs1ValueRejection {
    /// No characters at all. `X..20` has a minimum of one.
    Empty,
    /// More than the AI allows — [`MAX_GS1_LOT_CHARS`] or
    /// [`MAX_GS1_SERIAL_CHARS`] — counted in characters.
    TooLong {
        /// How many characters the value has.
        chars: usize,
    },
    /// A character outside CSET 82 — the first one met.
    OutsideCset82(char),
}

/// Whether `c` belongs to GS1 CSET 82, the character set of every `X`-typed
/// Application Identifier component — AI 10 and AI 21 among them.
///
/// 🚨 **The table below is ours, and it is not checked against a text.** The
/// syntax dictionary names the set (`"X": CSET 82`) without enumerating it; the
/// enumeration is in the GS1 General Specifications, which this repository does
/// not hold. What checks it instead is GS1's own Barcode Syntax Engine: the
/// Digital Link oracle corpus carries every printable ASCII character in an
/// AI 21 value together with this function's verdict, and GS1's engine has to
/// agree in both directions.
#[must_use]
pub const fn is_cset_82(c: char) -> bool {
    matches!(
        c,
        '!' | '"'
            | '%'
            | '&'
            | '\''
            | '('
            | ')'
            | '*'
            | '+'
            | ','
            | '-'
            | '.'
            | '/'
            | '0'..='9'
            | ':'
            | ';'
            | '<'
            | '='
            | '>'
            | '?'
            | 'A'..='Z'
            | '_'
            | 'a'..='z'
    )
}

/// A value GS1 admits in AI 21: one to [`MAX_GS1_SERIAL_CHARS`] characters, all
/// in CSET 82.
///
/// # Errors
///
/// [`Gs1ValueRejection`], naming the first rule the value breaks.
pub fn check_gs1_serial(value: &str) -> Result<(), Gs1ValueRejection> {
    check_cset_82_up_to(value, MAX_GS1_SERIAL_CHARS)
}

/// A value GS1 admits in AI 10: one to [`MAX_GS1_LOT_CHARS`] characters, all in
/// CSET 82.
///
/// # Errors
///
/// [`Gs1ValueRejection`], naming the first rule the value breaks.
pub fn check_gs1_lot(value: &str) -> Result<(), Gs1ValueRejection> {
    check_cset_82_up_to(value, MAX_GS1_LOT_CHARS)
}

/// `X..max`: one to `max` characters, all in CSET 82.
fn check_cset_82_up_to(value: &str, max: usize) -> Result<(), Gs1ValueRejection> {
    if value.is_empty() {
        return Err(Gs1ValueRejection::Empty);
    }
    let chars = value.chars().count();
    if chars > max {
        return Err(Gs1ValueRejection::TooLong { chars });
    }
    match value.chars().find(|c| !is_cset_82(*c)) {
        Some(c) => Err(Gs1ValueRejection::OutsideCset82(c)),
        None => Ok(()),
    }
}

/// W3C DID v1.0 clause 3.1: `method-specific-id = *( *idchar ":" ) 1*idchar`.
///
/// Colon-separated segments, of which only the last must be non-empty. Checked
/// because the shape is the whole claim the value makes — one carrying a raw
/// space or a truncated `%` escape is not a DID with a formatting blemish, it is
/// a string no resolver will accept, pointing at no passport.
fn is_method_specific_id(id: &str) -> bool {
    !id.is_empty() && !id.ends_with(':') && id.split(':').all(is_idchars)
}

/// `idchar = ALPHA / DIGIT / "." / "-" / "_" / pct-encoded`, where
/// `pct-encoded = "%" HEXDIG HEXDIG`.
fn is_idchars(segment: &str) -> bool {
    let mut chars = segment.chars();
    while let Some(c) = chars.next() {
        let ok = match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '.' | '-' | '_' => true,
            '%' => matches!(
                (chars.next(), chars.next()),
                (Some(hi), Some(lo)) if hi.is_ascii_hexdigit() && lo.is_ascii_hexdigit()
            ),
            _ => false,
        };
        if !ok {
            return false;
        }
    }
    true
}
