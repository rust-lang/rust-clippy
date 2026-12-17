#![allow(deprecated)]
#![warn(clippy::manual_trim_whitespaces)]

fn main() {
    let some_str = " foo ";
    // all method and closure combinations
    let _ = some_str.trim_matches(|c: char| c.is_whitespace());
    //~^ manual_trim_whitespaces

    let _ = some_str.trim_matches(|c: char| c.is_ascii_whitespace());
    //~^ manual_trim_whitespaces

    let _ = some_str.trim_start_matches(|c: char| c.is_whitespace());
    //~^ manual_trim_whitespaces

    let _ = some_str.trim_start_matches(|c: char| c.is_ascii_whitespace());
    //~^ manual_trim_whitespaces

    let _ = some_str.trim_end_matches(|c: char| c.is_whitespace());
    //~^ manual_trim_whitespaces

    let _ = some_str.trim_end_matches(|c: char| c.is_ascii_whitespace());
    //~^ manual_trim_whitespaces
    let _ = some_str.trim_left_matches(|c: char| c.is_whitespace());
    //~^ manual_trim_whitespaces
    let _ = some_str.trim_right_matches(|c: char| c.is_whitespace());
    //~^ manual_trim_whitespaces

    // works with String receivers
    let real_string = String::from(" foo ");
    let _ = real_string.trim_matches(|c: char| c.is_whitespace());
    //~^ manual_trim_whitespaces

    // works with &String receivers, via deref
    let borrowed_string = &String::from(" foo ");
    let _ = borrowed_string.trim_end_matches(|c: char| c.is_ascii_whitespace());
    //~^ manual_trim_whitespaces

    // works with literals
    let _ = "a literal string".trim_start_matches(|c: char| c.is_ascii_whitespace());
    //~^ manual_trim_whitespaces

    // works single-statement closue
    let _ = "a literal string".trim_start_matches(|c: char| c.is_ascii_whitespace());
    //~^ manual_trim_whitespaces

    // works within method chains
    //~v manual_trim_whitespaces
    let _ = "a literal string"
        .repeat(2)
        .trim_matches(|c: char| c.is_ascii_whitespace());

    // works inside functions
    let _ = "boo".replace("bo", "a literal string".trim_matches(|c: char| c.is_ascii_whitespace()));
    //~^ manual_trim_whitespaces

    // there is no ascii version of trim_left/trim_right methods, no lint
    let _ = "a literal string".trim_left_matches(|it: char| it.is_ascii_whitespace());
    let _ = "a literal string".trim_right_matches(|it: char| it.is_ascii_whitespace());

    // no trigger on wrong method call
    let _ = "qwerty".matches(|c: char| c.is_ascii_whitespace());

    // no trigger on wrong method call
    let _ = "cool_string".trim_matches(|c: char| c.is_ascii_control());

    // no trigger on different receiver call in closure
    let outer_char = 'p';
    let _ = "some_string".trim_matches(|c: char| outer_char.is_ascii_whitespace());

    // no trigger on non-str receiver
    let _ = Dummy {}.trim_matches(|c: char| c.is_ascii_whitespace());
}

#[clippy::msrv = "1.79.0"]
#[allow(deprecated)]
fn before_ascii_msrv() {
    // no lint
    let _ = "Megatron".trim_matches(|c: char| c.is_ascii_whitespace());
    let _ = "Optimus".trim_start_matches(|c: char| c.is_ascii_whitespace());
    let _ = "Jazz".trim_end_matches(|c: char| c.is_ascii_whitespace());
    let _ = "Soundwave".trim_left_matches(|c: char| c.is_ascii_whitespace());
    let _ = "Starscream".trim_right_matches(|c: char| c.is_ascii_whitespace());
}

struct Dummy {}
impl Dummy {
    pub fn trim_matches<F>(&self, pat: F) -> &str
    where
        F: FnOnce(char) -> bool,
    {
        "dummy"
    }
}
