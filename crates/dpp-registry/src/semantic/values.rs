//! The value shapes the model uses: unit values, value ranges, and dates.

use chrono::{DateTime, Datelike, SecondsFormat, Utc};
use dpp_domain::{
    DocumentReference, Histogram, LocalizedText, SelfDischargeReading, SelfDischargeUnit,
    TemperatureHistogram, TemperatureRange,
};
use serde_json::{Value, json};

use super::{ProjectionError, vocabulary};

/// Why a quantity is left out when it is not a finite number. JSON has no `NaN` or
/// infinity: `serde_json` writes either as `null`, and the model asks for a number.
pub(super) const NOT_FINITE: &str = "the recorded value is not a finite number";

/// Why a cycle lifetime of zero is left out: the model's integer has a minimum of 1.
pub(super) const ZERO_CYCLES: &str =
    "the expected lifetime in cycles is zero, and the model's minimum is 1";

/// A `{unit, value}` pair, the model's `unitValue`, or `None` when the value is not a
/// finite number: such a value is not stated.
pub(super) fn unit(notation: &str, value: f64) -> Option<Value> {
    value
        .is_finite()
        .then(|| json!({ "unit": vocabulary::unit(notation), "value": value }))
}

/// A `{unit, value}` pair with the value range it is stated against, the model's
/// `unitValueWithRange`, or `None` when the value is not a finite number. The range
/// is left off when there is none.
pub(super) fn unit_with_range(notation: &str, value: f64, range: Option<Value>) -> Option<Value> {
    let mut pair = unit(notation, value)?;
    if let (Some(range), Some(object)) = (range, pair.as_object_mut()) {
        object.insert("valueRange".to_owned(), range);
    }
    Some(pair)
}

/// Why a typed resource is left out when the passport holds no typed reference for it. The
/// model asks for a content type beside the link, and core states one only in a typed
/// reference: it is never read from a bare link or guessed from its extension.
pub(super) const NO_TYPED_RESOURCE: &str = "no typed document reference is recorded, and the model asks for a typed resource with a content type, which is never invented";

/// Why a typed resource is left out when the passport lists several references for it. The
/// model's element holds one resource, and core neither chooses one nor drops the others.
pub(super) const SEVERAL_RESOURCES: &str = "the passport lists several document references, and the model's element holds one resource, so none is chosen and none is dropped silently";

/// Why a text is left out when the passport states it only as plain text. The model keys the
/// text by language, and a plain string records none, so a language is never invented for it.
pub(super) const PLAIN_TEXT_HAS_NO_LANGUAGE: &str = "the passport states this text only as plain text with no language, and the model keys it by language, so none is invented for it";

/// The model's language-keyed text for a stored one: an object from each language tag to the
/// text in that language, the tags in canonical case and in order.
pub(super) fn language_keyed(text: &LocalizedText) -> Value {
    Value::Object(
        text.iter()
            .map(|(tag, text)| (tag.to_owned(), Value::String(text.to_owned())))
            .collect(),
    )
}

/// The model's `relatedResource` for a document reference: the stored media type as
/// `contentType`, the link as `url`, the title as `resourceTitle` when there is one, and the
/// language the document is written in as `language` when one is declared.
/// A reference's integrity is not written: the model's resource has no member for it.
pub(super) fn related_resource(document: &DocumentReference) -> Value {
    let mut resource = json!({
        "contentType": document.media_type(),
        "url": document.url(),
    });
    if let (Some(title), Some(object)) = (document.title(), resource.as_object_mut()) {
        object.insert("resourceTitle".to_owned(), json!(title));
    }
    if let (Some(language), Some(object)) = (document.language(), resource.as_object_mut()) {
        object.insert("language".to_owned(), json!(language));
    }
    resource
}

/// A temperature range the core passport records, as the model can state it.
#[derive(Clone)]
pub(super) enum Range {
    /// The passport records no range.
    Absent,
    /// A bound of the recorded range is not a finite number, so the range is not stated.
    NotFinite,
    /// The model's `valueRange` over the temperature characteristic. The model's range
    /// has no field for the reference the range was measured under, so none is written.
    Stated(Value),
}

/// The model's range for a recorded temperature range.
pub(super) fn temperature_range(range: Option<TemperatureRange>) -> Range {
    match range {
        None => Range::Absent,
        Some(range) if !(range.min_c.is_finite() && range.max_c.is_finite()) => Range::NotFinite,
        Some(range) => Range::Stated(json!({
            "observedCharacteristic": vocabulary::temperature(),
            "lowerBound": range.min_c,
            "upperBound": range.max_c,
            "unit": vocabulary::unit(vocabulary::DEGREE_CELSIUS),
        })),
    }
}

/// A month, as the model's `YYYY-MM` pattern wants it, in UTC.
pub(super) fn year_month(at: DateTime<Utc>) -> String {
    format!("{:04}-{:02}", at.year(), at.month())
}

/// A timestamp as an RFC 3339 `date-time` at whole seconds, in UTC.
pub(super) fn date_time(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// A whole number of years, or `None` when the figure has a fraction.
///
/// The model's expected lifetime in years is an integer. A fractional figure is not
/// rounded to fit, because that would state a lifetime the passport did not give.
pub(super) fn whole_years(years: f64) -> Option<u64> {
    let whole = years.is_finite() && years >= 0.0 && years.fract() == 0.0;
    // Below 2^53 every whole f64 is exact, so the cast keeps the figure as stated.
    (whole && years < 9.0e15).then_some(years as u64)
}

/// A milliohm figure in ohms. The model states resistance in ohms; the passport
/// states it in milliohms, and the conversion is exact in decimal.
pub(super) fn ohms_from_milliohms(milliohms: f64) -> f64 {
    milliohms / 1000.0
}

/// A self-discharge rate in percent per year. The model states the rate in the unit
/// `percent`, and its definition says per year; a rate stored per year is as it is, and a
/// rate stored per month is multiplied by twelve, which is exact in decimal. A rate is never
/// converted the other way.
///
/// # Errors
///
/// [`ProjectionError::UnmappedValue`] for a unit this build has no conversion for.
pub(super) fn percent_per_year(reading: &SelfDischargeReading) -> Result<f64, ProjectionError> {
    match reading.unit {
        SelfDischargeUnit::PercentPerMonth => Ok(reading.value * 12.0),
        SelfDischargeUnit::PercentPerYear => Ok(reading.value),
        _ => Err(ProjectionError::UnmappedValue {
            element: "selfDischargeRateSeries.unit",
        }),
    }
}

/// The model's `selfDischargingRateSet` for a series of dated rates, or `None` when any rate
/// of the series does not convert to a finite number.
///
/// `recordedTime` is the newest rate's time, and `selfDischargingRate` is the series in time
/// order, each rate in percent per year by [`percent_per_year`]. Rates of one moment keep the
/// order they were stored in. A series is stated whole or not at all: leaving one rate out
/// would leave a hole in the evolution the set describes.
///
/// # Errors
///
/// [`ProjectionError::UnmappedValue`] for a rate in a unit this build has no conversion for.
pub(super) fn self_discharging_rate_set(
    readings: &[SelfDischargeReading],
) -> Result<Option<Value>, ProjectionError> {
    let mut stated: Vec<(DateTime<Utc>, f64)> = Vec::with_capacity(readings.len());
    for reading in readings {
        let rate = percent_per_year(reading)?;
        if !rate.is_finite() {
            return Ok(None);
        }
        stated.push((reading.recorded_at, rate));
    }
    // `sort_by_key` is stable.
    stated.sort_by_key(|(at, _)| *at);
    let Some(&(newest, _)) = stated.last() else {
        return Ok(None);
    };
    let rates: Vec<Value> = stated
        .iter()
        .filter_map(|(_, rate)| unit(vocabulary::PERCENT, *rate))
        .collect();
    Ok(Some(json!({
        "recordedTime": date_time(newest),
        "selfDischargingRate": rates,
    })))
}

/// The model's histogram for a stored one: its two units as the model's measurement-unit
/// concepts, and each bin as it was recorded.
///
/// # Errors
///
/// [`ProjectionError::UnmappedValue`] for a unit this build has no concept for.
pub(super) fn histogram(histogram: &Histogram) -> Result<Value, ProjectionError> {
    let bins: Vec<Value> = histogram
        .bins()
        .iter()
        .map(|bin| {
            json!({
                "lowerBound": bin.lower_bound,
                "upperBound": bin.upper_bound,
                "binValue": bin.value,
            })
        })
        .collect();
    Ok(json!({
        "binRangeUnit": vocabulary::unit(vocabulary::histogram_range_unit(histogram.range_unit())?),
        "binValueUnit": vocabulary::unit(vocabulary::histogram_value_unit(histogram.value_unit())?),
        "bin": bins,
    }))
}

/// The model's `environmentalConditionHistogramSet` for a stored temperature histogram: one
/// histogram, with the temperature as the characteristic it observes.
///
/// # Errors
///
/// [`ProjectionError::UnmappedValue`] for a unit this build has no concept for.
pub(super) fn temperature_histogram_set(
    stored: &TemperatureHistogram,
) -> Result<Value, ProjectionError> {
    let mut histogram = histogram(stored.histogram())?;
    if let Some(object) = histogram.as_object_mut() {
        object.insert(
            "observedCharacteristic".to_owned(),
            json!(vocabulary::temperature()),
        );
    }
    Ok(json!({ "environmentalConditionHistogram": [histogram] }))
}
