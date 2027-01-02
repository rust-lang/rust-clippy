#![warn(clippy::duration_suboptimal_units)]

use std::time::Duration;

const DURATIONS: [Duration; 3] = [
    Duration::from_secs(60),
    //~^ duration_suboptimal_units
    Duration::from_secs(60 * 2),
    //~^ duration_suboptimal_units
    Duration::from_secs(60 * 3),
    //~^ duration_suboptimal_units
];

// test configurable threshold for `duration_suboptimal_units`
// https://github.com/rust-lang/rust-clippy/issues/18142
fn main() {
    let _ = Duration::from_secs(60);
    //~^ duration_suboptimal_units
}
