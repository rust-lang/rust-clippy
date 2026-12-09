//@check-pass
#![warn(clippy::ptr_arg)]

// #18228: checking whether `&Vec<&str>` can be `&[&str]` must not ICE when the
// slice type still has escaping bound regions and is passed to `&dyn Trait`.

pub trait Param {}
impl<T> Param for Vec<T> {}
fn g(_: &dyn Param) {}

pub fn vec_of_str_refs_passed_to_dyn(values: &Vec<&str>) {
    g(values);
}
