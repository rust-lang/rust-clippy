#![warn(clippy::manual_bool_toggle)]

fn main() {
    let mut some_bool = true;
    some_bool = !some_bool;
    //~^ manual_bool_toggle

    let foofoo = &mut some_bool;
    *foofoo = !*foofoo;
    //~^ manual_bool_toggle
}

#[clippy::msrv = "1.100.0"]
fn msrv_1_100() {
    let mut some_bool = true;
    some_bool = !some_bool;
    //~^ manual_bool_toggle
}

// Don't lint
#[clippy::msrv = "1.99.0"]
fn msrv_1_99() {
    let mut some_bool = true;
    some_bool = !some_bool;
}
