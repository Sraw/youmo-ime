//! Kotlin's number helpers where they throw: Rust panics alike, and the entries turn it into a problem.
use std::panic::catch_unwind;
use youmo_scene::kt::{round_int, round_long};
use youmo_scene::shape::coerce_in;

#[test]
fn rounding_is_math_rounds_and_nan_fails_as_kotlins() {
    assert_eq!(0, round_long(0.49999999999999994));
    assert_eq!(-2, round_long(-2.5));
    assert_eq!(3, round_int(2.5));
    assert_eq!(i32::MAX, round_int(1e300));
    assert!(catch_unwind(|| round_long(f64::NAN)).is_err());
    assert!(catch_unwind(|| round_int(f64::NAN)).is_err());
}

#[test]
fn coercing_into_an_empty_range_fails_as_kotlins() {
    assert_eq!(1.0, coerce_in(0.0, 1.0, 2.0));
    assert_eq!(2.0, coerce_in(5.0, 1.0, 1.0 + 1.0));
    assert!(catch_unwind(|| coerce_in(0.0, 2.0, 1.0)).is_err());
    // Kotlin compares the bounds with >, which a NaN never is: no throw, and NaN passes through
    assert!(coerce_in(f64::NAN, 0.0, 1.0).is_nan());
    assert_eq!(0.5, coerce_in(0.5, f64::NAN, 1.0));
}
