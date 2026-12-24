//! The [`ProductGroupData`] discriminated union and its per-audience redaction.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::aluminium::AluminiumData;
use super::battery::BatteryData;
use super::construction::ConstructionData;
use super::detergent::DetergentData;
use super::electronics::ElectronicsData;
use super::furniture::FurnitureData;
use super::mattress::MattressData;
use super::steel::SteelData;
use super::textile::TextileData;
use super::toy::ToyData;
use super::tyre::TyreData;
use super::unmodelled::UnmodelledPayload;
use crate::product_group::ProductGroup;
use crate::product_group::payload::ProductGroupPayload;

/// The largest integer in RFC 8785's interoperable exact-integer range.
const MAX_EXACT_INTEGER: f64 = 9_007_199_254_740_991.0;

/// Convert integral floating-point JSON numbers to integer JSON numbers before a typed read.
///
/// JSON Schema Validation draft-07 §6.1.1 defines an integer as a number with no fractional
/// part, not as a number written without a decimal point or exponent. A fetched passport can
/// therefore validate with `7.0` or `7e0` but fail a fixed-width integer read; that passport is
/// signed and cannot be rewritten. Normalizing here keeps the typed read consistent with the
/// schema without changing serialization.
///
/// Values above 2^53 − 1 stay floating-point numbers. That is the bound the workspace's RFC 8785
/// canonicaliser enforces: it refuses an integer above it, because two such integers can share
/// one canonical form, but it prints a double of the same value. Converting one would make a
/// document that canonicalised before refuse to canonicalise after. The bound is restated here
/// to avoid a dependency on a canonicalization crate. Negative values
/// become signed integers and are still refused by unsigned fields; non-integral and out-of-range
/// values likewise remain subject to serde's normal checks.
///
/// This also applies when `ProductGroupData` is used to parse input: an integral decimal or
/// exponent spelling is accepted and stored as an integer, as the schema already allows. The
/// recursive walk is bounded by serde_json's input nesting limit. Only fixed-width unsigned
/// integer fields gain anything; `f64` fields already read these spellings alike, and a decimal
/// such as `1.0000000000000001` is the same `1.0` to both serde_json and the schema. Proofs over
/// the received document are unaffected because RFC 8785 already canonicalizes `7.0` as `7`.
pub(super) fn integral_numbers(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(object) => {
            for value in object.values_mut() {
                integral_numbers(value);
            }
        }
        serde_json::Value::Array(values) => {
            for value in values {
                integral_numbers(value);
            }
        }
        serde_json::Value::Number(number) if number.is_f64() => {
            let Some(float) = number.as_f64() else {
                return;
            };
            if !float.is_finite() || float.fract() != 0.0 || float.abs() > MAX_EXACT_INTEGER {
                return;
            }
            let integer = if float < 0.0 {
                serde_json::Number::from(float as i64)
            } else {
                serde_json::Number::from(float as u64)
            };
            *value = serde_json::Value::Number(integer);
        }
        _ => {}
    }
}

/// Typed, product group-specific DPP data — replaces the opaque `compliance_data: Value`.
///
/// Serialises as an internally-tagged object where `"productGroup"` is the
/// discriminant field, e.g.:
/// ```json
/// { "productGroup": "battery", "productIdentifier": { "scheme": "gs1", "gtin": "09506000134352" }, "nominalVoltageV": 3.2, ... }
/// ```
/// ```json
/// { "productGroup": "textile", "fibreComposition": [...], "countryOfOrigin": "BD" }
/// ```
/// An unknown `product_group` tag deserialises to [`ProductGroupData::Other`], which keeps
/// both the tag and the payload verbatim. A known, schema-valid payload that this build
/// cannot read is retained by `Passport::from_stored` as [`ProductGroupData::Unread`]; the
/// hand-written `Deserialize` below never produces that variant.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ProductGroupData {
    /// Boxed, unlike its siblings. Battery carries more law than any other
    /// product group — the Annex XIII point 1 and point 4 tiers are most of
    /// `BatteryData` — and an unboxed variant makes *every* `ProductGroupData`, a
    /// toy's included, as large as the largest one. Boxing keeps the enum the
    /// size of its second-largest variant and costs one indirection on the
    /// battery path alone. Serde treats `Box<T>` as `T`, so the wire is
    /// unchanged.
    Battery(Box<BatteryData>),
    /// Boxed for the same reason as [`ProductGroupData::Battery`]: textile is the
    /// other product group with a real model rather than a stub, and leaving it
    /// inline would keep every variant the size of this one. The rule is the
    /// payload's size, not the product group — a stub that grows a body gets boxed
    /// when it does.
    Textile(Box<TextileData>),
    Steel(SteelData),
    Electronics(ElectronicsData),
    Construction(ConstructionData),
    Tyre(TyreData),
    Toy(ToyData),
    Aluminium(AluminiumData),
    Furniture(FurnitureData),
    Mattress(MattressData),
    Detergent(DetergentData),
    /// A product group this build has no typed variant for.
    ///
    /// The payload keeps the wire tag and the whole object verbatim. A passport
    /// for a product group added to the catalog after this crate was released
    /// survives a round trip unchanged, and still names the product it
    /// identifies — which is the property that makes adding a product group a
    /// data change rather than a release. See [`UnmodelledPayload`] for why it
    /// can only be built by deserialising or through [`Self::other`].
    Other(UnmodelledPayload),
    /// A known product group whose stored payload passed its recorded schema,
    /// but this build could not deserialize into its typed model.
    ///
    /// A schema can require the digits of a GS1 GTIN but cannot calculate its
    /// check digit (GS1 General Specifications, Release 26.0, §7.9.1). A
    /// signed passport fetched from another producer cannot be rewritten, so
    /// the stored read keeps its complete tagged payload and typed-read reason
    /// rather than refusing the passport. This variant is read, never issued:
    /// deserialization of input does not produce it, and every write path must
    /// refuse it as not evaluated.
    Unread {
        /// The known product group named by the stored payload.
        product_group: ProductGroup,
        /// The complete payload, including its `productGroup` tag.
        payload: serde_json::Value,
        /// Why this build's typed product-group model could not read the payload.
        reason: String,
    },
}

// ─── Wire format ─────────────────────────────────────────────────────────────
//
// Hand-written because the product group tag is open. `#[serde(tag = "productGroup")]`
// enumerates its variants at compile time and rejects anything else, which
// would make the wire the one closed part of an otherwise data-driven product group
// model: the catalog, the schema registry and the plugin manifests are all
// keyed by string, so a product group added to the catalog would still fail to
// deserialize until this crate was released.
//
// The shape is unchanged — an internally-tagged object with `product_group` as the
// discriminant. Only the unknown-tag behaviour differs: fall through to
// `Other`, keeping tag and payload, instead of failing.

impl Serialize for ProductGroupData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Serialise the payload, then stamp the tag onto it. Going through
        // `Value` keeps one definition of the tag rather than repeating the
        // struct field list per variant.
        let mut value = match self {
            Self::Battery(d) => serde_json::to_value(d),
            Self::Textile(d) => serde_json::to_value(d),
            Self::Steel(d) => serde_json::to_value(d),
            Self::Electronics(d) => serde_json::to_value(d),
            Self::Construction(d) => serde_json::to_value(d),
            Self::Tyre(d) => serde_json::to_value(d),
            Self::Toy(d) => serde_json::to_value(d),
            Self::Aluminium(d) => serde_json::to_value(d),
            Self::Furniture(d) => serde_json::to_value(d),
            Self::Mattress(d) => serde_json::to_value(d),
            Self::Detergent(d) => serde_json::to_value(d),
            Self::Other(unmodelled) => Ok(unmodelled.data().clone()),
            Self::Unread { payload, .. } => Ok(payload.clone()),
        }
        .map_err(serde::ser::Error::custom)?;

        let tag = self.product_group();
        if let serde_json::Value::Object(ref mut map) = value {
            map.insert(
                "productGroup".to_owned(),
                serde_json::Value::String(tag.wire_str().to_owned()),
            );
        }
        value.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ProductGroupData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;

        let value = serde_json::Value::deserialize(deserializer)?;
        let tag = value
            .get("productGroup")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| D::Error::missing_field("productGroup"))?
            .to_owned();

        // A typed variant ignores the `product_group` key it does not declare, so the
        // whole object can be handed to it unchanged.
        macro_rules! typed {
            ($variant:ident) => {{
                let mut typed_value = value.clone();
                integral_numbers(&mut typed_value);
                serde_json::from_value(typed_value)
                    .map(Self::$variant)
                    .map_err(D::Error::custom)
            }};
        }

        match ProductGroup::from_wire_tag(&tag) {
            ProductGroup::Battery => typed!(Battery),
            ProductGroup::Textile => typed!(Textile),
            ProductGroup::Steel => typed!(Steel),
            ProductGroup::Electronics => typed!(Electronics),
            ProductGroup::Construction => typed!(Construction),
            ProductGroup::Tyre => typed!(Tyre),
            ProductGroup::Toy => typed!(Toy),
            ProductGroup::Aluminium => typed!(Aluminium),
            ProductGroup::Furniture => typed!(Furniture),
            ProductGroup::Mattress => typed!(Mattress),
            ProductGroup::Detergent => typed!(Detergent),
            ProductGroup::Other(product_group) => {
                Ok(Self::Other(UnmodelledPayload::new(product_group, value)))
            }
        }
    }
}

impl ProductGroupData {
    /// Build an untyped payload, reading the tag from the object's own
    /// `product_group` field. Falls back to `"other"` when the object carries none.
    ///
    /// Returns `None` if `data` is not a JSON object, or if the tag names a
    /// product group this build *does* type.
    ///
    /// # Why this can fail
    ///
    /// `Other` holding a typed product group's tag would be a second representation of
    /// that product group which does not compare equal to the first: `Other("battery")`
    /// is not `ProductGroup::Battery` under `Eq` or `Hash`, would miss every typed
    /// match arm, and would be refused by `validate_product_group_data` even though the
    /// same bytes deserialize into a valid `Battery`. Deserialization already
    /// routes known tags to their variants; this constructor must not offer a
    /// way around it.
    ///
    /// **A non-object payload is refused for a different and sharper reason.**
    /// [`Serialize`] stamps the `product_group` tag onto the payload only when it is an
    /// object, so an array or scalar serialises with no tag at all. Two things
    /// follow, and the second is the one that matters:
    ///
    /// 1. It does not round-trip — [`Deserialize`] requires a `product_group` key and
    ///    rejects what this produced.
    /// 2. `dpp-aas`'s unknown-product group backstop keys off that tag. With no tag it
    ///    returns early, leaving the payload to a policy whose default class is
    ///    `Public` — so an untagged array's contents would be served to every
    ///    audience.
    ///
    /// Only a Rust caller could construct one: deserialization cannot, since it
    /// needs the object to find the tag in the first place. Refusing here closes
    /// it at the only door it has — [`UnmodelledPayload`]'s fields are private,
    /// so there is no struct literal to go round it.
    #[must_use]
    pub fn other(mut data: serde_json::Value) -> Option<Self> {
        let map = data.as_object_mut()?;
        let product_group = map
            .get("productGroup")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("other")
            .to_owned();
        // `Other::data` is documented as the full object *including* its
        // `product_group` key, and `Deserialize` builds it that way. An untagged input
        // would otherwise produce a value that serialises with the tag and
        // deserialises back unequal to itself — the same value, two shapes,
        // depending on whether it had been through the wire yet.
        map.entry("productGroup")
            .or_insert_with(|| serde_json::Value::String(product_group.clone()));
        match ProductGroup::from_wire_tag(&product_group) {
            ProductGroup::Other(_) => {
                Some(Self::Other(UnmodelledPayload::new(product_group, data)))
            }
            _ => None,
        }
    }

    /// The payload a build **without** `product_group`'s typed variant would
    /// deserialise, for testing the untyped lane against a group whose schema
    /// ships.
    ///
    /// Test-only, and it goes round [`Self::other`]'s refusal of a typed tag on
    /// purpose: every shipped schema has a typed variant in this build, so the
    /// case cannot otherwise be built.
    #[cfg(test)]
    pub(crate) fn as_if_untyped(product_group: &str, data: serde_json::Value) -> Self {
        Self::Other(UnmodelledPayload::new(product_group.to_owned(), data))
    }

    /// Returns the `ProductGroup` discriminant for this data.
    pub fn product_group(&self) -> ProductGroup {
        match self {
            ProductGroupData::Battery(_) => ProductGroup::Battery,
            ProductGroupData::Textile(_) => ProductGroup::Textile,
            ProductGroupData::Steel(_) => ProductGroup::Steel,
            ProductGroupData::Electronics(_) => ProductGroup::Electronics,
            ProductGroupData::Construction(_) => ProductGroup::Construction,
            ProductGroupData::Tyre(_) => ProductGroup::Tyre,
            ProductGroupData::Toy(_) => ProductGroup::Toy,
            ProductGroupData::Aluminium(_) => ProductGroup::Aluminium,
            ProductGroupData::Furniture(_) => ProductGroup::Furniture,
            ProductGroupData::Mattress(_) => ProductGroup::Mattress,
            ProductGroupData::Detergent(_) => ProductGroup::Detergent,
            ProductGroupData::Other(unmodelled) => {
                ProductGroup::Other(unmodelled.product_group().to_owned())
            }
            ProductGroupData::Unread { product_group, .. } => product_group.clone(),
        }
    }

    /// The product **model** identifier this product group's data carries, if any.
    ///
    /// A registry registration made at item level must link the model
    /// identifier where a model design exists for the product, and a batch-level
    /// one must do the same — so a caller building a registration needs to know
    /// which field, for this product group, *is* the model identifier. That is
    /// domain knowledge about the product group, which is why it lives here
    /// rather than in whatever assembles the registration.
    ///
    /// `None` is a substantive answer, not a fallback: it says this product
    /// group models no model identifier, which is the lawful state for products
    /// that have no model design. An [`Unread`](Self::Unread) payload has no
    /// typed answer either, so callers must not treat it as a pass.
    ///
    /// [`ProductGroupData::Other`] returns `None` because the payload is untyped
    /// and this build cannot say which key is a model identifier. `Unread` also
    /// returns `None`, because its model identifier was not validated by the
    /// typed model.
    #[must_use]
    /// Each group answers this in its own file, and
    /// [`ProductGroupPayload`] gives it no default — so adding a product group
    /// is still a compile error until someone has read the act and written the
    /// answer down. That was the exhaustive match's whole purpose; it is now
    /// enforced next to the data instead of three matches away from it.
    pub fn model_identifier(&self) -> Option<&str> {
        self.payload()?.model_identifier()
    }

    /// The payload behind this variant, as the questions it can answer.
    ///
    /// One `match` where there were three. [`ProductGroupData::Other`] answers
    /// what its untyped payload can answer, while `Unread` returns no typed
    /// answers because this build could not validate the data.
    fn payload(&self) -> Option<&dyn ProductGroupPayload> {
        match self {
            Self::Battery(d) => Some(&**d),
            Self::Textile(d) => Some(&**d),
            Self::Steel(d) => Some(d),
            Self::Electronics(d) => Some(d),
            Self::Construction(d) => Some(d),
            Self::Tyre(d) => Some(d),
            Self::Toy(d) => Some(d),
            Self::Aluminium(d) => Some(d),
            Self::Furniture(d) => Some(d),
            Self::Mattress(d) => Some(d),
            Self::Detergent(d) => Some(d),
            Self::Other(unmodelled) => Some(unmodelled),
            Self::Unread { .. } => None,
        }
    }

    /// The unique product identifier this product group's data carries, if
    /// any — in whichever EN 18219 clause 5 scheme issued it.
    ///
    /// Every typed variant carries one, so a `None` for a well-formed record is
    /// a record that does not identify its product — which is what makes this
    /// usable as a presence check where [`Self::gtin`] no longer is.
    ///
    /// `Other` answers with the `productIdentifier` its untyped payload
    /// carries. An identifier is keyed and shaped by EN 18219 clause 5 rather
    /// than by any one act, so it can be read without a typed variant — and a
    /// product group added to the catalog after this crate shipped then still
    /// registers and prints a carrier. A payload carrying none, or one that is
    /// not a valid clause 5 identifier, answers `None`. `Unread` also answers
    /// `None`: its identifier was not validated by the typed model and cannot
    /// be used as a key.
    pub fn product_identifier(&self) -> Option<&crate::identifier::ProductIdentifier> {
        self.payload()?.product_identifier()
    }

    /// The GTIN carried by this product group's typed data, if any.
    ///
    /// 🚨 `None` can mean the group carries no identifier, carries an identifier
    /// under EN 18219 scheme 2 or 3 (which have no GTIN), carries an untyped
    /// [`Other`](Self::Other) identifier that cannot be validated as a GTIN, or
    /// is [`Unread`](Self::Unread) and has no typed identifier. A caller using
    /// this as a "does this identify a product?" check is asking the wrong
    /// question: [`Self::product_identifier`] is the one to use when the data
    /// is typed.
    pub fn gtin(&self) -> Option<&str> {
        self.payload()?.gtin()
    }

    /// Every actor identifier this product group's typed data carries, each with the
    /// JSON Pointer of its place under `productGroupData`, as the group's own file
    /// answers it.
    ///
    /// `Unread` answers with none: its data has no typed reading, and it is refused
    /// at the write gate on its own account.
    pub fn actor_identifiers(&self) -> Vec<(&'static str, &crate::identifier::ActorIdentifier)> {
        self.payload()
            .map(ProductGroupPayload::actor_identifiers)
            .unwrap_or_default()
    }

    /// Every refusal of this product group's own rules between its fields, which its JSON
    /// schema cannot state. `Unread` has no typed reading to check, and answers with none.
    pub fn cross_field_errors(&self) -> Vec<crate::field_error::FieldError> {
        self.payload()
            .map(ProductGroupPayload::cross_field_errors)
            .unwrap_or_default()
    }

    /// The JSON pointer of each `f64` in the data that `wanted` accepts.
    ///
    /// Asked of the typed data and not of this enum, whose `Serialize` goes through JSON
    /// and has lost by then what a number that is not finite was.
    pub(crate) fn numbers(&self, wanted: &dyn Fn(f64) -> bool) -> Vec<String> {
        use crate::field_error::numbers;
        match self {
            Self::Battery(d) => numbers(d, wanted),
            Self::Textile(d) => numbers(d, wanted),
            Self::Steel(d) => numbers(d, wanted),
            Self::Electronics(d) => numbers(d, wanted),
            Self::Construction(d) => numbers(d, wanted),
            Self::Tyre(d) => numbers(d, wanted),
            Self::Toy(d) => numbers(d, wanted),
            Self::Aluminium(d) => numbers(d, wanted),
            Self::Furniture(d) => numbers(d, wanted),
            Self::Mattress(d) => numbers(d, wanted),
            Self::Detergent(d) => numbers(d, wanted),
            Self::Other(unmodelled) => numbers(unmodelled.data(), wanted),
            Self::Unread { payload, .. } => numbers(payload, wanted),
        }
    }

    /// The rules for what this group's act has a passport state before its first publish,
    /// if it has such rules.
    pub fn mandatory_content(&self) -> Option<&dyn crate::product_group::MandatoryContent> {
        self.payload()?.mandatory_content()
    }

    /// Substances of very high concern declared by this product group's typed
    /// data, where its schema carries them.
    ///
    /// `None` distinguishes "this group was never asked" from `Some(&[])`,
    /// "asked and none present" — the SVHC lints run on the second and stay
    /// silent on the first. It also means `Unread`, whose SVHC declarations
    /// have not been evaluated; use the lint result, which marks that case
    /// explicitly, rather than treating it as cleared.
    pub fn svhc_substances(&self) -> Option<&[super::common::SvhcSubstance]> {
        self.payload()?.svhc_substances()
    }

    /// The product category this passport's data declares, if its group has
    /// one.
    ///
    /// This is what makes a credential's product-category scope enforceable: a
    /// credential may narrow itself to a category, and until something could
    /// read one off a passport there was nothing to compare it against.
    ///
    /// **`None` does not mean "unscoped".** Five groups model no category;
    /// [`ProductGroupData::Other`] and [`ProductGroupData::Unread`] are untyped
    /// payloads whose keys this build cannot interpret. A caller enforcing
    /// scope must treat an unanswerable axis as *unsatisfied* — a restriction that cannot be
    /// evaluated has not been met — never as satisfied, which would read the
    /// restriction as its opposite.
    ///
    /// See [`ProductGroupPayload::product_category`] for which field each group
    /// answers with and why.
    #[must_use]
    pub fn product_category(&self) -> Option<&str> {
        self.payload()?.product_category()
    }
}
