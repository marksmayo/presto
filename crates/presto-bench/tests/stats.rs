//! Small statistics over samples.

use presto_bench::stats::{max, mean, median, min, stddev};

#[test]
fn nothing_has_no_statistics() {
    assert_eq!(median(&[]), None);
    assert_eq!(mean(&[]), None);
    assert_eq!(stddev(&[]), None);
    assert_eq!(min(&[]), None);
    assert_eq!(max(&[]), None);
}

#[test]
fn the_median_is_the_middle_one_or_the_mean_of_the_two_middle_ones_whatever_the_order() {
    assert_eq!(median(&[5.0]), Some(5.0));
    assert_eq!(median(&[3.0, 1.0, 2.0]), Some(2.0));
    assert_eq!(median(&[4.0, 1.0, 3.0, 2.0]), Some(2.5));
}

#[test]
fn the_mean_is_the_sum_over_the_count() {
    assert_eq!(mean(&[2.0, 4.0, 9.0]), Some(5.0));
}

#[test]
fn a_single_sample_has_no_spread_and_several_have_the_sample_standard_deviation() {
    assert_eq!(stddev(&[7.0]), None);
    // mean 5, squared deviations 9 + 1 + 1 + 9 = 20, over n - 1 = 3: sqrt(20 / 3).
    let s = stddev(&[2.0, 4.0, 6.0, 8.0]).unwrap();
    assert!((s - (20.0f64 / 3.0).sqrt()).abs() < 1e-12, "{s}");
    assert_eq!(stddev(&[3.0, 3.0, 3.0]), Some(0.0));
}

#[test]
fn the_extremes_are_found_wherever_they_are() {
    assert_eq!(min(&[3.0, -1.0, 2.0]), Some(-1.0));
    assert_eq!(max(&[3.0, -1.0, 2.0]), Some(3.0));
    assert_eq!(min(&[4.0]), Some(4.0));
    assert_eq!(max(&[4.0]), Some(4.0));
}
