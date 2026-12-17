#![warn(clippy::unnecessary_as_slice)]
#![allow(clippy::const_is_empty, clippy::ptr_arg)]
#![expect(unused)]

trait SliceExt {
    fn my_len(&self) -> usize;
}

impl SliceExt for [u32] {
    fn my_len(&self) -> usize {
        self.len()
    }
}

fn by_ref(vals: &mut Vec<u32>) {
    let _ = vals.as_slice().len();
    //~^ unnecessary_as_slice
    let _ = vals.as_slice().is_empty();
    //~^ unnecessary_as_slice
    let _ = vals.as_slice().iter();
    //~^ unnecessary_as_slice
    let _ = vals.as_slice().first();
    //~^ unnecessary_as_slice

    let _ = vals.as_mut_slice().len();
    //~^ unnecessary_as_slice
    let _ = vals.as_mut_slice().is_empty();
    //~^ unnecessary_as_slice
    let _ = vals.as_mut_slice().iter_mut();
    //~^ unnecessary_as_slice
}

fn by_value(mut vals: Vec<u32>) {
    let _ = vals.as_slice().len();
    //~^ unnecessary_as_slice
    let _ = vals.as_mut_slice().len();
    //~^ unnecessary_as_slice
}

fn custom_trait_method(mut vals: Vec<u32>) {
    let _ = vals.as_slice().my_len();
    let _ = vals.as_mut_slice().my_len();
}

fn no_lint_cases(vals: &mut Vec<u32>) {
    // Don't lint as_slice() received by a value
    let s = vals.as_slice();
    let _ = s.len();

    fn takes_slice(_: &[u32]) {}
    takes_slice(vals.as_slice());

    let _ = vals.len();
    let _ = vals.is_empty();

    fn non_recv(_: &[u32]) {}
    // Don't lint as_slice() when it's not the receiver of the method call
    non_recv(vals.as_slice());

    // Don't lint if as_slice() is in a macro.
    macro_rules! as_slice_in_macro {
        ($vals:expr) => {
            let _ = $vals.as_slice().len();
            let _ = $vals.as_mut_slice().len();
        };
    }

    as_slice_in_macro!(vals);

    trait NoLintTrait {
        fn foo(&self) -> usize;
        fn bar(&mut self) -> usize;
    }

    impl NoLintTrait for Vec<u32> {
        fn foo(&self) -> usize {
            1
        }
        fn bar(&mut self) -> usize {
            2
        }
    }

    impl NoLintTrait for [u32] {
        fn foo(&self) -> usize {
            3
        }
        fn bar(&mut self) -> usize {
            4
        }
    }

    // Don't lint trait method calls.
    let _ = vals.as_slice().foo();
    let _ = vals.as_mut_slice().bar();
}

fn no_lint_non_vec(vals: &[u32]) {
    // vec_as_slice diagnostic item should only applies to Vec::as_slice
    let _ = vals.len();
    let _ = vals.is_empty();
}

// Don't lint if the parent method is `as_ptr` or `as_mut_ptr`
fn no_lint_as_ptr(vals: &mut Vec<u32>) {
    let _ = vals.as_ptr();
    let _ = vals.as_mut_ptr();

    let _ = vals.as_slice().as_ptr();
    let _ = vals.as_mut_slice().as_mut_ptr();
}

// Don't lint when a trait in scope implements a method with the same name as a slice inherent method
mod issue_shadowing {
    pub trait Collection<T> {
        fn iter(&self) -> impl Iterator<Item = (usize, T)>;
    }

    impl<T: Clone> Collection<T> for Vec<T> {
        fn iter(&self) -> impl Iterator<Item = (usize, T)> {
            // `self.iter()` would recurse infinitely
            self.as_slice().iter().cloned().enumerate()
        }
    }

    pub fn in_scope_free_fn<T: Clone>(v: &Vec<T>) -> impl Iterator<Item = (usize, T)> {
        // `Collection` is in scope, so `v.iter()` would call `Collection::iter`
        v.as_slice().iter().cloned().enumerate()
    }

    pub fn generic_bound_not_met<T>(v: &Vec<T>) {
        // `T: Clone` is not met, so `v.iter()` calls `[T]::iter`
        let _ = v.as_slice().iter();
        //~^ unnecessary_as_slice
    }

    pub trait MutSort {
        fn sort(&mut self);
    }

    impl<T: Ord> MutSort for Vec<T> {
        fn sort(&mut self) {
            self.as_mut_slice().sort();
        }
    }

    mod inner {
        pub trait HiddenTrait<T> {
            fn first(&self) -> usize;
        }
    }

    impl<T> inner::HiddenTrait<T> for Vec<T> {
        fn first(&self) -> usize {
            // Even without importing `HiddenTrait`, `self.first()` resolves to `HiddenTrait::first`
            self.as_slice().first().map_or(0, |_| 1)
        }
    }

    pub fn hidden_trait_not_in_scope(v: &Vec<u32>) {
        // `inner::HiddenTrait` is not in scope here, so `v.first()` calls `[u32]::first`
        let _ = v.as_slice().first();
        //~^ unnecessary_as_slice
    }

    trait ByRefOnRefVec {
        fn last(&self) -> usize;
    }

    impl<T> ByRefOnRefVec for &Vec<T> {
        fn last(&self) -> usize {
            0
        }
    }

    pub fn by_ref_on_ref_vec(v_val: Vec<u32>, v_ref: &Vec<u32>) {
        // `v_val.last()` calls `[u32]::last` (requires two autorefs for `&Vec<u32>::last(&self)`)
        let _: Option<&u32> = v_val.as_slice().last();
        //~^ unnecessary_as_slice
        // `v_ref.last()` calls `ByRefOnRefVec::last`
        let _ = v_ref.as_slice().last();
    }

    trait ByValOnRefVec {
        fn split_first(self) -> usize;
    }

    impl<T> ByValOnRefVec for &Vec<T> {
        fn split_first(self) -> usize {
            0
        }
    }

    pub fn by_val_on_ref_vec(v_val: Vec<u32>) {
        // `v_val.split_first()` autorefs to `&v_val` and calls `ByValOnRefVec::split_first`
        let _ = v_val.as_slice().split_first();
    }

    pub struct NotClone;

    trait BlanketClone {
        fn chunks(&self, n: usize) -> bool;
    }

    impl<T: Clone> BlanketClone for T {
        fn chunks(&self, _n: usize) -> bool {
            false
        }
    }

    pub fn blanket_on_ref_vec(v: &Vec<NotClone>) {
        // `&Vec<NotClone>: Clone`, so `v.chunks(1)` calls `BlanketClone::chunks`
        let _ = v.as_slice().chunks(1);
    }

    trait MyLen {
        fn len(&self) -> usize;
    }

    impl<T> MyLen for Vec<T> {
        fn len(&self) -> usize {
            // `Vec::len` is an inherent method, so `self.len()` calls `Vec::len` directly
            self.as_slice().len()
            //~^ unnecessary_as_slice
        }
    }

    trait RefRefLen {
        fn len(self) -> usize;
    }

    impl<T> RefRefLen for &&Vec<T> {
        fn len(self) -> usize {
            0
        }
    }

    pub fn ref_ref_len(v: &&Vec<u32>) {
        // `v.len()` calls `RefRefLen::len` instead of `Vec::len`
        let _ = v.as_slice().len();
    }
}

fn main() {}
