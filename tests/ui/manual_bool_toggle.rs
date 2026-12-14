#![warn(clippy::manual_bool_toggle)]

fn main() {
    let mut some_bool = true;
    some_bool = !some_bool;
    //~^ manual_bool_toggle

    let foofoo = &mut some_bool;
    *foofoo = !*foofoo;
    //~^ manual_bool_toggle
}

fn side_effect(value: &mut bool) -> &mut bool {
    println!("side effect");
    value
}

fn should_not_lint_side_effect(value: &mut bool) {
    *side_effect(value) = !*side_effect(value);
}

fn should_not_lint_macros(mut x: bool) {
    macro_rules! flip {
        () => {
            x = !x
        };
    }
    flip!();
    // no lint

    macro_rules! not {
        ($e:expr) => {
            !$e
        };
    }
    x = not!(x);
    // no lint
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
