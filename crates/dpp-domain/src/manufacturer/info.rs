//! [`ManufacturerInfo`] embedded in the passport.

use serde::{Deserialize, Serialize};

use crate::field_error::FieldError;
use crate::identifier::ActorIdentifier;

/// Manufacturer information embedded in the passport.
///
/// # The contact obligation this has to satisfy
///
/// ESPR **Art. 27(6)** names four elements, and it is unusually direct about
/// where they go:
///
/// > manufacturers shall indicate their **name, registered trade name or
/// > registered trade mark, postal address** at which, and **electronic means of
/// > communication** through which, they can be contacted: (a) **on the public
/// > part of the digital product passport**, where applicable […]
///
/// Most of Annex III lists what a delegated act *may* specify for a product
/// group. This is not that: it is a direct duty on the manufacturer for any
/// product a delegated act covers, and the act's only role is the "where
/// applicable" of whether the product has a passport at all. That makes it the
/// strongest data-content claim in the Regulation on this type.
///
/// The same four-element floor appears in ESPR Art. 29(3) (importer),
/// Art. 4(4) of Regulation (EU) 2019/1020, and Art. 16(3) of Regulation (EU)
/// 2023/988. [`ResponsibleOperator`](crate::operator::ResponsibleOperator)
/// already carries it for the operator side; this type reuses its **field
/// names** rather than sharing a type, because the two records differ in what
/// else they carry and in which of their fields are required.
///
/// # What is still not enforceable
///
/// Art. 27(6) closes with *"The address shall indicate a single point where the
/// manufacturer can be contacted."* [`address`](Self::address) is a free string,
/// so nothing here can check that — and a structured address could not either,
/// because "single point" is a property of the content rather than the shape. It
/// is stated so that a reader knows it is unchecked, not to imply it is.
///
/// # Why these fields are public
///
/// `manufacturer` carries no entry in
/// [`PASSPORT_FIELD_DISCLOSURE`](crate::disclosure::PASSPORT_FIELD_DISCLOSURE),
/// so it and its nested keys default to [`Public`](crate::disclosure::Disclosure::Public).
/// For these two that is not an oversight to be tidied up later — Art. 27(6)(a)
/// puts the contact details **on the public part** specifically, so classifying
/// them anywhere else would break the obligation the fields exist to satisfy.
/// The registered trade mark and the identifier are public with them: the first
/// is one of Art. 38(7)'s three ways to identify the manufacturer, and the second
/// identifies the same party.
/// The web address, e-mail address and telephone number are public with them:
/// Art. 38(7) of Regulation (EU) 2023/1542 has the first two indicated on the
/// battery, and Annex VI Part A(b) of Regulation (EU) 2026/405 puts the telephone
/// number in the passport beside the postal and electronic address.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManufacturerInfo {
    /// The manufacturer's legal entity name.
    ///
    /// One of the three alternatives Art. 27(6) offers for identification; the
    /// trading name is [`registered_trade_name`](Self::registered_trade_name)
    /// and is frequently different.
    pub name: String,
    /// Postal address at which the manufacturer can be contacted.
    pub address: String,
    /// Registered trade name or registered trade mark, where it differs from
    /// [`name`](Self::name).
    ///
    /// Art. 27(6) names it separately from the legal name — *"name, registered
    /// trade name or registered trade mark"* — because the two routinely differ,
    /// and the one a reader holding the product sees is the trading one. A
    /// single `name` field doing duty for both cannot say which it holds, so a
    /// consumer matching a product to its manufacturer has nothing reliable to
    /// match on.
    ///
    /// `Option`, because the envelope is additive-only: a document written
    /// before this field existed deserialises as `None`. `None` means **not
    /// stated** — including the common case where the legal name *is* the
    /// trading name and there is nothing separate to record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registered_trade_name: Option<String>,
    /// Registered trade mark, where the manufacturer identifies itself by one.
    ///
    /// Art. 38(7) of Regulation (EU) 2023/1542: *"Manufacturers shall indicate on
    /// the battery their name, registered trade name or registered trade mark"*,
    /// and Annex VI Part A point 1 has the label carry the information identifying
    /// the manufacturer in accordance with that paragraph. The three are
    /// alternatives, and a mark is not a name: a word mark and a trading name can
    /// differ, so [`registered_trade_name`](Self::registered_trade_name) cannot
    /// hold both.
    ///
    /// `Option`, because the envelope is additive-only: a document written before
    /// this field existed deserialises as `None`, which means **not stated**.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registered_trade_mark: Option<String>,
    /// Electronic means of communication through which the manufacturer can be
    /// contacted — an email address, or a contact URL.
    ///
    /// **Not** [`did_web_url`](Self::did_web_url), and the distinction is the
    /// reason this field exists. A DID document resolves keys. Nothing in it is
    /// required to be a mailbox or a form, so it is not a channel through which
    /// a person can be contacted, and treating it as one would satisfy
    /// Art. 27(6) on paper while leaving a reader with no way to reach anybody.
    ///
    /// `Option` for the additive reason above; `None` means not stated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub electronic_address: Option<String>,
    /// The manufacturer's web address.
    ///
    /// Art. 38(7) of Regulation (EU) 2023/1542 has the manufacturer indicate its
    /// "postal address, indicating a single contact point, and, if available, web
    /// and email address". It sits **beside**
    /// [`electronic_address`](Self::electronic_address) and does not replace it:
    /// that field stays the ESPR Art. 27(6) contact channel, and one value cannot
    /// say which of two things it is.
    ///
    /// When present it is an absolute `http` or `https` URL, the scheme in any
    /// letter case (RFC 3986 section 3.1), checked by `Passport::validate`. It is
    /// a locator that is followed and never compared, and it is stored as written.
    ///
    /// `Option`, because the envelope is additive-only: a document written before
    /// this field existed deserialises as `None`, which means **not stated**.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
    /// The manufacturer's e-mail address.
    ///
    /// Art. 38(7) of Regulation (EU) 2023/1542 has the manufacturer indicate its
    /// "postal address, indicating a single contact point, and, if available, web
    /// and email address". It sits **beside**
    /// [`electronic_address`](Self::electronic_address) and does not replace it:
    /// that field stays the ESPR Art. 27(6) contact channel.
    ///
    /// When present it is non-blank and has exactly one `@` with text on each
    /// side, checked by `Passport::validate`. That is a shape check and no more;
    /// whether the mailbox exists is not something a record can say.
    ///
    /// `Option`, because the envelope is additive-only: a document written before
    /// this field existed deserialises as `None`, which means **not stated**.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// The manufacturer's telephone number.
    ///
    /// Annex VI Part A(b) of Regulation (EU) 2026/405 has the passport include
    /// "the name, postal and electronic address and telephone number of the
    /// manufacturer". The Regulation gives no format for the number, and neither
    /// does this type: `Passport::validate` refuses only a blank one.
    ///
    /// `Option`, because the envelope is additive-only: a document written before
    /// this field existed deserialises as `None`, which means **not stated**.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub telephone: Option<String>,
    /// ISO 3166-1 alpha-2 country of the manufacturer, e.g. `"DE"`.
    ///
    /// # Why this is its own field
    ///
    /// It had none, so it was written into [`address`](Self::address) — five
    /// bulk importers map a `manufacturerCountry` column straight onto it, and
    /// the battery importer additionally accepts a full `manufacturerAddress`
    /// under the same alias, so nothing downstream can tell which of the two a
    /// given passport carries.
    ///
    /// Country is structural rather than descriptive. Whether an operator is
    /// established in the Union is what separates a manufacturer from an
    /// importer or an authorised representative, and that distinction decides
    /// who carries the passport obligation. The registry also identifies
    /// operators by EORI, which is country-prefixed and cannot be cross-checked
    /// against a country buried in free text.
    ///
    /// Every product group's own `countryOfOrigin` is constrained to
    /// `^[A-Z]{2}$` in its JSON Schema. The manufacturer's country was the one
    /// that had no field to constrain.
    ///
    /// `Option`, because the envelope is additive-only: a document written
    /// before this field existed must still deserialise, and it does, as `None`.
    /// `None` means "not stated" and never "stateless" — it is not a claim
    /// about the manufacturer.
    ///
    /// Validated by [`ManufacturerInfo::validate_country`], which is a
    /// **membership** check against the assigned ISO 3166-1 alpha-2 set, not a
    /// two-uppercase-letters shape check: `XX` and `QZ` are refused.
    #[serde(default)]
    pub country: Option<String>,
    /// The manufacturer's `did:web` URL, e.g. `https://acme.example.com/.well-known/did.json`
    pub did_web_url: Option<String>,
    /// The manufacturer's own unique identifier, typed by EN 18219 clause 6
    /// scheme, whoever the responsible operator is.
    ///
    /// The responsible operator's identifier is on the operator, and the
    /// operator is the manufacturer only in some passports. This is the
    /// manufacturer's, so a passport can carry it when the two differ. CIRPASS-2's
    /// battery shapes (0.4.1) require a unique manufacturer identifier, long-list
    /// attribute 10, at `dpp:hasManufacturer / dpp:hasUniqueOperatorIdentifier`.
    ///
    /// The same type the responsible operator uses, and read the same way: a
    /// schema-valid GLN with a wrong check digit is kept as unverified, and a
    /// scheme this build does not know is kept as it came. Both are refused by
    /// [`ActorIdentifier::validate`] on a write path.
    ///
    /// `Option`, because the envelope is additive-only: a document written before
    /// this field existed deserialises as `None`, which means **not stated**.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identifier: Option<ActorIdentifier>,
}

impl ManufacturerInfo {
    /// `Err` with the offending value when `country` is present and is not an
    /// assigned ISO 3166-1 alpha-2 code. `Ok(())` when it is absent — an
    /// unstated country is not an invalid one.
    ///
    /// Separate from `Passport::validate`'s inline field checks so the rule has
    /// one home: the importers that populate this field validate a row before a
    /// `Passport` exists to validate.
    pub fn validate_country(&self) -> Result<(), &str> {
        match self.country.as_deref() {
            Some(code) if !dpp_rules::country_code_valid(code) => Err(code),
            _ => Ok(()),
        }
    }

    /// Push one error for each of `website`, `email` and `telephone` that is
    /// present and fails its check; an absent one is not an error.
    ///
    /// - `website` is an absolute `http` or `https` URL, the scheme in any letter
    ///   case ([`dpp_rules::common::identifier::is_absolute_web_locator`]);
    /// - `email` is non-blank and has exactly one `@` with text on each side,
    ///   and nothing more: no mailbox grammar is applied, because a stricter
    ///   check would refuse addresses the Regulation never excludes;
    /// - `telephone` is non-blank, because neither Regulation names a format.
    pub(crate) fn check_contact(&self, errors: &mut Vec<FieldError>) {
        if let Some(website) = &self.website
            && !dpp_rules::common::identifier::is_absolute_web_locator(website)
        {
            errors.push(FieldError {
                field: "/manufacturer/website".to_owned(),
                message: format!(
                    "manufacturer.website must be an absolute http or https URL, got {website:?}"
                ),
            });
        }
        if let Some(email) = &self.email {
            let shaped = email.trim().split_once('@').is_some_and(|(local, domain)| {
                !local.is_empty() && !domain.is_empty() && !domain.contains('@')
            });
            if !shaped {
                errors.push(FieldError {
                    field: "/manufacturer/email".to_owned(),
                    message: format!(
                        "manufacturer.email must have exactly one '@' with text on each side, got {email:?}"
                    ),
                });
            }
        }
        if let Some(telephone) = &self.telephone
            && telephone.trim().is_empty()
        {
            errors.push(FieldError {
                field: "/manufacturer/telephone".to_owned(),
                message: "manufacturer.telephone must not be blank".to_owned(),
            });
        }
    }
}
