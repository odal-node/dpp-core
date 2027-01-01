//! A histogram has at least one bin and no negative bin value, on construction and on read.

use serde_json::json;

use super::super::*;

fn bins() -> Vec<HistogramBin> {
    vec![
        HistogramBin::new(-20.0, 0.0, 1.5),
        HistogramBin::new(0.0, 40.0, 0.0),
    ]
}

#[test]
fn a_histogram_keeps_its_units_and_its_bins_in_order() {
    let histogram = Histogram::new(
        HistogramRangeUnit::Celsius,
        HistogramValueUnit::Hours,
        bins(),
    )
    .expect("a valid histogram");
    assert_eq!(histogram.range_unit(), HistogramRangeUnit::Celsius);
    assert_eq!(histogram.value_unit(), HistogramValueUnit::Hours);
    assert_eq!(histogram.bins(), bins().as_slice());
    assert_eq!(
        serde_json::to_value(&histogram).expect("serialises"),
        json!({
            "rangeUnit": "degreeCelsius",
            "valueUnit": "hour",
            "bins": [
                { "lowerBound": -20.0, "upperBound": 0.0, "value": 1.5 },
                { "lowerBound": 0.0, "upperBound": 40.0, "value": 0.0 }
            ]
        })
    );
}

#[test]
fn a_histogram_without_a_bin_is_refused() {
    let refusal = Histogram::new(
        HistogramRangeUnit::Percent,
        HistogramValueUnit::Percent,
        vec![],
    )
    .expect_err("no bin");
    assert_eq!(refusal, HistogramError::NoBins);
}

#[test]
fn a_negative_bin_value_is_refused_and_the_first_one_is_named() {
    let mut bins = bins();
    bins.push(HistogramBin::new(40.0, 60.0, -0.5));
    bins.push(HistogramBin::new(60.0, 80.0, -1.0));
    let refusal = Histogram::new(HistogramRangeUnit::Celsius, HistogramValueUnit::Hours, bins)
        .expect_err("a negative value");
    assert_eq!(refusal, HistogramError::NegativeBinValue { bin: 2 });
}

#[test]
fn a_figure_that_is_not_a_finite_number_is_refused() {
    for bin in [
        HistogramBin::new(f64::NAN, 1.0, 1.0),
        HistogramBin::new(0.0, f64::INFINITY, 1.0),
        HistogramBin::new(0.0, 1.0, f64::NAN),
    ] {
        let refusal = Histogram::new(
            HistogramRangeUnit::Percent,
            HistogramValueUnit::Hours,
            vec![bin],
        )
        .expect_err("not finite");
        assert_eq!(refusal, HistogramError::NotFinite { bin: 0 });
    }
}

#[test]
fn bounds_that_are_reversed_or_overlap_are_kept_as_recorded() {
    let histogram = Histogram::new(
        HistogramRangeUnit::Celsius,
        HistogramValueUnit::Hours,
        vec![
            HistogramBin::new(10.0, 0.0, 1.0),
            HistogramBin::new(-5.0, 5.0, 1.0),
        ],
    )
    .expect("the bounds are not compared");
    assert_eq!(histogram.bins().len(), 2);
}

#[test]
fn reading_refuses_what_construction_refuses_and_nothing_else() {
    let wire = |bins: serde_json::Value| json!({ "rangeUnit": "degreeCelsius", "valueUnit": "hour", "bins": bins });
    let bin = |value: f64| json!({ "lowerBound": 0.0, "upperBound": 1.0, "value": value });
    assert!(serde_json::from_value::<Histogram>(wire(json!([bin(1.0)]))).is_ok());
    assert!(serde_json::from_value::<Histogram>(wire(json!([]))).is_err());
    assert!(serde_json::from_value::<Histogram>(wire(json!([bin(-1.0)]))).is_err());
    assert!(
        serde_json::from_value::<Histogram>(
            json!({ "rangeUnit": "kelvin", "valueUnit": "hour", "bins": [bin(1.0)] })
        )
        .is_err()
    );
    assert!(
        serde_json::from_value::<Histogram>(
            json!({ "rangeUnit": "degreeCelsius", "valueUnit": "hour" })
        )
        .is_err()
    );
}

#[test]
fn a_temperature_histogram_states_celsius_and_no_other_unit() {
    let histogram =
        TemperatureHistogram::new(HistogramValueUnit::Hours, bins()).expect("a valid histogram");
    assert_eq!(
        histogram.histogram().range_unit(),
        HistogramRangeUnit::Celsius
    );
    let wire = serde_json::to_value(&histogram).expect("serialises");
    assert_eq!(wire["rangeUnit"], json!("degreeCelsius"));
    assert_eq!(
        serde_json::from_value::<TemperatureHistogram>(wire).expect("reads back"),
        histogram
    );

    let percent = json!({ "rangeUnit": "percent", "valueUnit": "hour", "bins": [
        { "lowerBound": 0.0, "upperBound": 1.0, "value": 1.0 }
    ] });
    assert!(serde_json::from_value::<TemperatureHistogram>(percent.clone()).is_err());
    // The general form reads it, and converting it refuses.
    let general: Histogram = serde_json::from_value(percent).expect("a histogram");
    assert_eq!(
        TemperatureHistogram::try_from(general).expect_err("percent bounds"),
        HistogramError::RangeUnit {
            expected: HistogramRangeUnit::Celsius
        }
    );
}

#[test]
fn a_state_of_charge_histogram_states_percent_and_no_other_unit() {
    let histogram = StateOfChargeHistogram::new(HistogramValueUnit::Percent, bins())
        .expect("a valid histogram");
    assert_eq!(
        histogram.histogram().range_unit(),
        HistogramRangeUnit::Percent
    );
    let wire = serde_json::to_value(&histogram).expect("serialises");
    assert_eq!(wire["rangeUnit"], json!("percent"));
    assert_eq!(
        serde_json::from_value::<StateOfChargeHistogram>(wire).expect("reads back"),
        histogram
    );

    let celsius = json!({ "rangeUnit": "degreeCelsius", "valueUnit": "percent", "bins": [
        { "lowerBound": 0.0, "upperBound": 1.0, "value": 1.0 }
    ] });
    assert!(serde_json::from_value::<StateOfChargeHistogram>(celsius.clone()).is_err());
    let general: Histogram = serde_json::from_value(celsius).expect("a histogram");
    assert_eq!(
        StateOfChargeHistogram::try_from(general).expect_err("celsius bounds"),
        HistogramError::RangeUnit {
            expected: HistogramRangeUnit::Percent
        }
    );
}

#[test]
fn a_pinned_histogram_refuses_what_a_histogram_refuses() {
    assert_eq!(
        TemperatureHistogram::new(HistogramValueUnit::Hours, vec![]).expect_err("no bin"),
        HistogramError::NoBins
    );
    assert_eq!(
        StateOfChargeHistogram::new(
            HistogramValueUnit::Hours,
            vec![HistogramBin::new(0.0, 1.0, -1.0)]
        )
        .expect_err("a negative value"),
        HistogramError::NegativeBinValue { bin: 0 }
    );
}
