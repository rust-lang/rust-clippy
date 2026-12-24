#![warn(clippy::matching_never)]

#[clippy::msrv = "1.99"]
fn msrv_1_99(x: !) -> u8 {
    match x {}
}

#[clippy::msrv = "1.100"]
fn msrv_1_100(x: !) -> u8 {
    match x {}
    //~^ matching_never
}

fn main() {}
