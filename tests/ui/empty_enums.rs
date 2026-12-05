#![warn(clippy::empty_enums)]
// Enable never type to test empty enum lint

enum Empty {}
//~^ empty_enums

mod issue15910 {
    enum NotReallyEmpty {
        #[cfg(false)]
        Hidden,
    }

    enum OneVisibleVariant {
        #[cfg(false)]
        Hidden,
        Visible,
    }

    enum CfgInsideVariant {
        Variant(#[cfg(false)] String),
    }
}

fn main() {}
#[clippy::msrv = "1.99.0"]
fn below_msrv() {
    enum Empty {}
}

#[clippy::msrv = "1.100.0"]
fn at_msrv() {
    enum Empty {}
    //~^ empty_enums
}
