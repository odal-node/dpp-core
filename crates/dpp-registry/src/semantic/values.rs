//! The value shapes the model uses: unit values, value ranges, and dates.

use chrono::{DateTime, Datelike, SecondsFormat, Utc};
use dpp_domain::TemperatureRange;
use serde_json::{Value, json};

use super::vocabulary;

/// A `{unit, value}` pair, the model's `unitValue`.
pub(super) fn unit(notation: &str, value: f64) -> Value {
    json!({ "unit": vocabulary::unit(notation), "value": value })
}

/// A `{unit, value}` pair with the value range it is stated against, the model's
/// `unitValueWithRange`. The range is left off when there is none.
pub(super) fn unit_with_range(notation: &str, value: f64, range: Option<Value>) -> Value {
    let mut pair = unit(notation, value);
    if let (Some(range), Some(object)) = (range, pair.as_object_mut()) {
        object.insert("valueRange".to_owned(), range);
    }
    pair
}

/// A temperature range, the model's `valueRange` over the temperature
/// characteristic. The model's range has no field for the reference the range was
/// measured under, so none is written.
pub(super) fn temperature_range(range: TemperatureRange) -> Value {
    json!({
        "observedCharacteristic": vocabulary::temperature(),
        "lowerBound": range.min_c,
        "upperBound": range.max_c,
        "unit": vocabulary::unit(vocabulary::DEGREE_CELSIUS),
    })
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
