//! The core keys and the registrant and manufacturer blocks of the public document.

use dpp_domain::{
    BatteryData, Granularity, InstrumentCatalog, ManufacturerInfo, Passport, ProductIdentifier,
};
use serde_json::{Map, Value, json};

use super::draft::Draft;
use super::{AccessLevel, ProjectionError, values, vocabulary};

const PUB: AccessLevel = AccessLevel::Pub;

/// Emit the core keys, the registrant and the manufacturer into the public document.
pub(super) fn emit(
    draft: &mut Draft,
    passport: &Passport,
    battery: &BatteryData,
) -> Result<(), ProjectionError> {
    draft.emit(
        PUB,
        "digitalProductPassportId",
        json!(passport.id.to_string()),
    );
    draft.put(
        PUB,
        "uniqueProductIdentifier",
        unique_identifier(&battery.product_identifier).map(Value::from),
        "the product identifier is in a scheme this build does not model",
    );
    granularity(draft, passport)?;
    draft.emit(
        PUB,
        "dppStatus",
        json!(vocabulary::instance_status(&passport.status)),
    );
    draft.emit(
        PUB,
        "lastUpdate",
        json!(values::date_time(passport.updated_at)),
    );
    content_specifications(draft, passport);

    draft.put(
        PUB,
        "registrantIdentity",
        passport
            .responsible_operator
            .as_ref()
            .map(|snapshot| snapshot.operator.did.trim())
            .filter(|did| !did.is_empty())
            .map(|did| json!(did)),
        "no responsible operator is recorded for the passport",
    );
    manufacturer(draft, passport);
    Ok(())
}

/// The passport's recorded content specifications, as the model's
/// `contentSpecificationIds`, in every document.
///
/// The value is what the passport records, unchanged and in its order. It is never
/// derived from the subgroup: which specifications a passport follows depends on the
/// release it was written against, so the passport records them and the projection
/// does not compute them. The model's shapes ask for one at every level, the
/// restricted ones included, so each document carries the list.
fn content_specifications(draft: &mut Draft, passport: &Passport) {
    for level in AccessLevel::ALL {
        let value = (!passport.content_specifications.is_empty())
            .then(|| json!(passport.content_specifications));
        draft.put(
            level,
            "contentSpecificationIds",
            value,
            "no content specification is recorded",
        );
    }
}

/// The product identifier as the model states it. A GS1 GTIN is its 14-digit
/// form; an identification link or a decentralised identifier is its own text.
fn unique_identifier(identifier: &ProductIdentifier) -> Option<String> {
    match identifier {
        ProductIdentifier::Gs1 { gtin } => Some(gtin.as_str().to_owned()),
        ProductIdentifier::IdentificationLink { url } => Some(url.clone()),
        ProductIdentifier::Did { did } => Some(did.clone()),
        _ => None,
    }
}

/// The level the document states. See [`settle_granularity`].
fn granularity(draft: &mut Draft, passport: &Passport) -> Result<(), ProjectionError> {
    let level = settle_granularity(
        passport.granularity,
        InstrumentCatalog::new().granularity_for("battery"),
    )?;
    let value = level
        .map(vocabulary::granularity)
        .transpose()?
        .map(Value::from);
    draft.put(
        PUB,
        "granularity",
        value,
        "neither the passport nor the instrument catalog fixes a level for batteries",
    );
    Ok(())
}

/// The level the document states, given the level the passport states and the one
/// the instrument catalog fixes for batteries.
///
/// **The act wins.** Where the catalog fixes a level (Regulation (EU) 2023/1542
/// Art. 77 fixes item level for batteries), that is the level, and a passport that
/// states another is refused: the registry holds the registration to the act's
/// level, so the projection must not state a different one. Where the catalog
/// fixes none, the passport's own level stands. The level is never defaulted: when
/// neither names one, the element is left out.
pub(super) fn settle_granularity(
    stated: Option<Granularity>,
    fixed: Option<Granularity>,
) -> Result<Option<Granularity>, ProjectionError> {
    match (stated, fixed) {
        (Some(stated), Some(fixed)) if stated != fixed => {
            Err(ProjectionError::GranularityContradictsAct {
                stated: vocabulary::granularity_notation(stated)?,
                fixed: vocabulary::granularity_notation(fixed)?,
            })
        }
        (stated, fixed) => Ok(fixed.or(stated)),
    }
}

fn manufacturer(draft: &mut Draft, passport: &Passport) {
    let info = &passport.manufacturer;
    let name = info.name.trim();
    let trade_name = info
        .registered_trade_name
        .as_deref()
        .map(str::trim)
        .filter(|trade| !trade.is_empty());
    let identification = (!name.is_empty()).then(|| {
        let mut object = Map::new();
        object.insert("manufacturerName".to_owned(), json!(name));
        if let Some(trade) = trade_name {
            object.insert("manufacturerTradeName".to_owned(), json!(trade));
        }
        if let Some(mark) = info
            .registered_trade_mark
            .as_deref()
            .map(str::trim)
            .filter(|mark| !mark.is_empty())
        {
            object.insert("manufacturerTrademark".to_owned(), json!(mark));
        }
        Value::Object(object)
    });
    draft.put(
        PUB,
        "manufacturerIdentification",
        identification,
        "the manufacturer's name is empty",
    );
    if trade_name.is_none() {
        draft.omit(
            PUB,
            "manufacturerIdentification.manufacturerTradeName",
            "no registered trade name is recorded",
        );
    }
    if info
        .registered_trade_mark
        .as_deref()
        .is_none_or(|mark| mark.trim().is_empty())
    {
        draft.omit(
            PUB,
            "manufacturerIdentification.manufacturerTrademark",
            "no registered trade mark is recorded",
        );
    }

    let address = info.address.trim();
    draft.put(
        PUB,
        "manufacturerPostalAddress",
        (!address.is_empty()).then(|| json!(address)),
        "the manufacturer's postal address is empty",
    );

    let contact = contact_details(info);
    let website = contact
        .as_ref()
        .is_some_and(|object| object.get("manufacturerWebsite").is_some());
    let email = contact
        .as_ref()
        .is_some_and(|object| object.get("manufacturerEmail").is_some());
    // Where either explicit field is stated, it is the source, so an absent member is not
    // recorded. Otherwise the electronic address is the source, and its reason says what
    // that address does not give.
    let explicit = stated(&info.website).is_some() || stated(&info.email).is_some();
    draft.put(
        PUB,
        "manufacturerContactDetails",
        contact,
        "no website or e-mail address is recorded, and the electronic address is neither a web address nor an e-mail address",
    );
    if !website {
        draft.omit(
            PUB,
            "manufacturerContactDetails.manufacturerWebsite",
            if explicit {
                "no website is recorded"
            } else {
                "no website is recorded, and the electronic address is not a web address"
            },
        );
    }
    if !email {
        draft.omit(
            PUB,
            "manufacturerContactDetails.manufacturerEmail",
            if explicit {
                "no e-mail address is recorded"
            } else {
                "no e-mail address is recorded, and the electronic address is not an e-mail address"
            },
        );
    }
}

/// The manufacturer's contact as the model's website and e-mail members.
///
/// The passport's own [`website`](dpp_domain::ManufacturerInfo::website) and
/// [`email`](dpp_domain::ManufacturerInfo::email) are the source: a web address
/// becomes the website and an e-mail address becomes a `mailto:` URI. A blank one
/// is not stated.
///
/// **Only when neither is stated** is the single
/// [`electronic_address`](dpp_domain::ManufacturerInfo::electronic_address)
/// classified by its shape instead, as a web address (the website), a `mailto:` URI or an
/// address with an `@` (the e-mail), the scheme in any letter case (RFC 3986 section
/// 3.1) and the value emitted as stated. That is the fallback for a document written
/// before the two fields existed, which states only the electronic address. Once
/// either field is stated the electronic address is not read, so it can neither
/// fill the member the other left out nor contradict the one stated.
fn contact_details(info: &ManufacturerInfo) -> Option<Value> {
    let mut object = Map::new();
    let (website, email) = (stated(&info.website), stated(&info.email));
    if website.is_some() || email.is_some() {
        if let Some(website) = website {
            object.insert("manufacturerWebsite".to_owned(), json!(website));
        }
        if let Some(email) = email {
            object.insert("manufacturerEmail".to_owned(), json!(mailto(email)));
        }
    } else {
        let address = stated(&info.electronic_address)?;
        if has_scheme(address, "https://") || has_scheme(address, "http://") {
            object.insert("manufacturerWebsite".to_owned(), json!(address));
        } else if has_scheme(address, "mailto:") || address.contains('@') {
            object.insert("manufacturerEmail".to_owned(), json!(mailto(address)));
        } else {
            return None;
        }
    }
    Some(Value::Object(object))
}

/// What a contact field states: its text without surrounding white space, or nothing
/// when it is absent or blank.
fn stated(value: &Option<String>) -> Option<&str> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

/// An e-mail address as a `mailto:` URI, leaving one that already is, in any letter
/// case: a URI scheme is case-insensitive (RFC 3986 section 3.1).
///
/// RFC 6068 section 2 has the address percent-encoded: the local part and the domain
/// each keep the unreserved characters, the sub-delimiters `!$'()*+,;` and `:`, and
/// every other octet of the UTF-8 form becomes `%XX`. The `@` between them stays.
/// 🚨 `#` and `?` must be among those encoded. In a URI a `#` starts the fragment and
/// a `?` starts the header fields, so `sales#team@example.com`, which is a valid
/// RFC 5322 address, written bare would name the mailbox `sales`. `%` is encoded so
/// that a literal one is not read as an escape.
fn mailto(address: &str) -> String {
    if has_scheme(address, "mailto:") {
        return address.to_owned();
    }
    let mut uri = String::from("mailto:");
    match address.split_once('@') {
        Some((local, domain)) => {
            encode_mailto_part(local, &mut uri);
            uri.push('@');
            encode_mailto_part(domain, &mut uri);
        }
        None => encode_mailto_part(address, &mut uri),
    }
    uri
}

/// Whether `value` starts with `scheme`, a lower-case prefix such as `mailto:`, in any
/// letter case.
fn has_scheme(value: &str, scheme: &str) -> bool {
    value
        .get(..scheme.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(scheme))
}

/// Append `part` with every octet outside RFC 6068's unreserved and sub-delimiter
/// sets, and outside `:`, as `%XX` in upper-case hex.
fn encode_mailto_part(part: &str, out: &mut String) {
    for byte in part.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~!$'()*+,;:".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
}
