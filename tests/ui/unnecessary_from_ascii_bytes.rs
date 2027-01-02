#![warn(clippy::unnecessary_from_ascii_bytes)]

use std::str::FromStr;

fn from_ascii_bytes_radix() {
    let _ = u32::from_ascii_bytes_radix("A", 16).unwrap();
    //~^ unnecessary_from_ascii_bytes

    let s = "B";
    let _ = u32::from_ascii_bytes_radix(s, 16).unwrap();
    //~^ unnecessary_from_ascii_bytes

    use std::num::NonZero;
    let _ = NonZero::<u32>::from_ascii_bytes_radix(s, 16).unwrap();
    //~^ unnecessary_from_ascii_bytes

    let _ = <NonZero<u32>>::from_ascii_bytes_radix("C", 16).unwrap();
    //~^ unnecessary_from_ascii_bytes

    let _ = std::num::NonZeroU32::from_ascii_bytes_radix("D", 16).unwrap();
    //~^ unnecessary_from_ascii_bytes

    let _ = std::num::NonZeroU32::from_ascii_bytes_radix(String::from("E"), 16).unwrap();
    //~^ unnecessary_from_ascii_bytes

    let _ = std::num::NonZeroU32::from_ascii_bytes_radix(b"F", 16).unwrap(); // No lint expected
}

fn from_ascii_bytes() {
    let _ = u32::from_ascii_bytes("A").unwrap();
    //~^ unnecessary_from_ascii_bytes

    let s = "B";
    let _ = u32::from_ascii_bytes(s).unwrap();
    //~^ unnecessary_from_ascii_bytes

    use std::num::NonZero;
    let _ = NonZero::<u32>::from_ascii_bytes(s).unwrap();
    //~^ unnecessary_from_ascii_bytes

    let _ = <NonZero<u32>>::from_ascii_bytes("C").unwrap();
    //~^ unnecessary_from_ascii_bytes

    let _ = std::num::NonZeroU32::from_ascii_bytes("D").unwrap();
    //~^ unnecessary_from_ascii_bytes

    let _ = std::num::NonZeroU32::from_ascii_bytes(String::from("E")).unwrap();
    //~^ unnecessary_from_ascii_bytes

    let _ = std::num::NonZeroU32::from_ascii_bytes(b"F").unwrap(); // No lint expected
}

fn main() {}
