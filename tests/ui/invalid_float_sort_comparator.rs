#![warn(clippy::invalid_float_sort_comparator)]

use std::cmp::Ordering;

fn invalid_float_sort_comparator<T: PartialOrd>(a: &T, b: &T) -> Ordering {
    a.partial_cmp(b).unwrap_or(Ordering::Equal)
}

fn valid_float_sort_comparator<T: PartialOrd>(a: &T, b: &T) -> Ordering {
    a.partial_cmp(b).unwrap()
}

fn main() {
    let mut floats32: [f32; 0] = [];
    let mut floats64: [f64; 0] = [];
    let mut integers: [i32; 0] = [];

    // Basic detection: f32
    floats32.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    //~^ invalid_float_sort_comparator
    floats32.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Less));
    //~^ invalid_float_sort_comparator
    floats32.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Greater));
    //~^ invalid_float_sort_comparator
    floats32.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    //~^ invalid_float_sort_comparator
    floats32.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Less));
    //~^ invalid_float_sort_comparator
    floats32.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Greater));
    //~^ invalid_float_sort_comparator

    // Basic detection: f64
    floats64.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    //~^ invalid_float_sort_comparator
    floats64.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Less));
    //~^ invalid_float_sort_comparator
    floats64.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Greater));
    //~^ invalid_float_sort_comparator
    floats64.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    //~^ invalid_float_sort_comparator
    floats64.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Less));
    //~^ invalid_float_sort_comparator
    floats64.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Greater));
    //~^ invalid_float_sort_comparator

    // Named generic comparator, instantiated with floats
    floats32.sort_by(invalid_float_sort_comparator);
    //~^ invalid_float_sort_comparator
    floats64.sort_unstable_by(invalid_float_sort_comparator);
    //~^ invalid_float_sort_comparator

    // A local import does not change the comparison.
    floats64.sort_by(|a, b| {
        //~^ invalid_float_sort_comparator
        use std::cmp::Ordering::Equal;
        a.partial_cmp(b).unwrap_or(Equal)
    });

    // A named constant fallback.
    const FALLBACK: Ordering = Ordering::Equal;
    floats64.sort_by(|a, b| b.partial_cmp(a).unwrap_or(FALLBACK));
    //~^ invalid_float_sort_comparator

    // Destructured reference parameters.
    floats64.sort_by(|&a, &b| a.partial_cmp(&b).unwrap_or(Ordering::Equal));
    //~^ invalid_float_sort_comparator

    // No warning: comparing against a captured value, not the other comparator input.
    let other = 1.0_f64;
    floats64.sort_by(|&a, _| a.partial_cmp(&other).unwrap_or(Ordering::Equal));

    // No warning: NaN values are handled explicitly using total_cmp.
    floats64.sort_by(|a, b| {
        if a.is_nan() || b.is_nan() {
            return a.total_cmp(b);
        }
        a.partial_cmp(b).unwrap_or(Ordering::Equal)
    });

    // No warning: valid fallback ordering.
    floats64.sort_by(|a, b| a.partial_cmp(b).unwrap_or(a.total_cmp(b)));

    // No warning: integer comparison
    integers.sort_by(invalid_float_sort_comparator);
    integers.sort_unstable_by(invalid_float_sort_comparator);

    // No warning: total_cmp
    floats64.sort_by(f64::total_cmp);
    floats64.sort_unstable_by(f64::total_cmp);

    // No warning: explicitly rejecting incomparable values
    floats64.sort_by(|a, b| a.partial_cmp(b).unwrap());
    floats64.sort_by(valid_float_sort_comparator);

    // No warning: partial_cmp outside sorting
    let a = f64::NAN;
    let b = 1.0;
    let _ = a.partial_cmp(&b).unwrap_or(Ordering::Equal);
}
