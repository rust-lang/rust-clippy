//@revisions: old next
//@[old] compile-flags: -Znext-solver=coherence
//@[next] compile-flags: -Znext-solver=globally
//@[next] error-in-other-file: overflow evaluating the requirement

#![feature(type_alias_impl_trait)]
#![warn(clippy::new_ret_no_self)]

mod issue10041 {
    struct Bomb;

    impl Bomb {
        // Hidden <Rhs = Self> default generic parameter.
        pub fn new() -> impl PartialOrd {
            0i32
        }
    }

    // TAIT with self-referencing bounds
    type X = impl std::ops::Add<Output = X>;

    struct Bomb2;

    impl Bomb2 {
        #[define_opaque(X)]
        pub fn new() -> X {
            //~[old]^ ERROR: overflow evaluating the requirement
            //~[next]^^ ERROR: item does not constrain
            0i32
        }
    }
}

fn main() {}
