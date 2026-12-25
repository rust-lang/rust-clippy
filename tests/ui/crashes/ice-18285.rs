//@check-pass

#![warn(clippy::len_without_is_empty)]

// Issue: #18285, a false positive on const trait item,
// since this lint only check for method rather than constants.

#[expect(non_upper_case_globals)]
pub trait LowercaseConstantLen {
    const len: u32;
}
