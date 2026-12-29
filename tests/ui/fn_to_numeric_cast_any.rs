#![warn(clippy::fn_to_numeric_cast_any)]
#![expect(clippy::fn_to_numeric_cast, clippy::fn_to_numeric_cast_with_truncation)]
#![allow(function_casts_as_integer)]
//@aux-build:non-exhaustive-enum.rs
//@no-rustfix

extern crate non_exhaustive_enum;
use non_exhaustive_enum::ExtVariantNonExhaustiveClikeEnum;

fn foo() -> u8 {
    0
}

fn generic_foo<T>(x: T) -> T {
    x
}

trait Trait {
    fn static_method() -> u32 {
        2
    }
}

struct Struct;

impl Trait for Struct {}

fn fn_pointer_to_integer() {
    let _ = foo as i8;
    //~^ fn_to_numeric_cast_any

    let _ = foo as i16;
    //~^ fn_to_numeric_cast_any

    let _ = foo as i32;
    //~^ fn_to_numeric_cast_any

    let _ = foo as i64;
    //~^ fn_to_numeric_cast_any

    let _ = foo as i128;
    //~^ fn_to_numeric_cast_any

    let _ = foo as isize;
    //~^ fn_to_numeric_cast_any

    let _ = foo as u8;
    //~^ fn_to_numeric_cast_any

    let _ = foo as u16;
    //~^ fn_to_numeric_cast_any

    let _ = foo as u32;
    //~^ fn_to_numeric_cast_any

    let _ = foo as u64;
    //~^ fn_to_numeric_cast_any

    let _ = foo as u128;
    //~^ fn_to_numeric_cast_any

    let _ = foo as usize;
    //~^ fn_to_numeric_cast_any
}

fn static_method_to_integer() {
    let _ = Struct::static_method as usize;
    //~^ fn_to_numeric_cast_any
}

fn fn_with_fn_arg(f: fn(i32) -> u32) -> usize {
    f as usize
    //~^ fn_to_numeric_cast_any
}

fn fn_with_generic_static_trait_method<T: Trait>() -> usize {
    T::static_method as usize
    //~^ fn_to_numeric_cast_any
}

fn closure_to_fn_to_integer() {
    let clos = |x| x * 2_u32;

    let _ = (clos as fn(u32) -> u32) as usize;
    //~^ fn_to_numeric_cast_any
}

fn fn_to_raw_ptr() {
    let _ = foo as *const ();
    let _ = foo as *mut ();
}

fn cast_fn_to_self() {
    // Casting to the same function pointer type should be permitted.
    let _ = foo as fn() -> u8;
}

fn cast_generic_to_concrete() {
    // Casting to a more concrete function pointer type should be permitted.
    let _ = generic_foo as fn(usize) -> usize;
}

fn cast_closure_to_fn() {
    // Casting a closure to a function pointer should be permitted.
    let id = |x| x;
    let _ = id as fn(usize) -> usize;
}

// https://github.com/rust-lang/rust-clippy/issues/18087
// Should not provide misleading suggestions when function return value is not castable.
fn not_castable() {
    fn unit() {
        println!("unit");
    }

    fn string() -> String {
        String::from("str")
    }

    fn boolean() -> bool {
        false
    }

    fn ret_char() -> char {
        'a'
    }

    fn fat_raw_ptr() -> *const str {
        "str" as *const str
    }

    #[expect(clippy::manual_dangling_ptr)]
    fn raw_ptr() -> *const u8 {
        1_u8 as *const u8
    }

    enum CLikeAdt {
        A,
    }
    fn c_like_adt() -> CLikeAdt {
        CLikeAdt::A
    }

    fn float32() -> f32 {
        0.1
    }

    fn float64() -> f64 {
        0.1
    }

    // defined in current crate
    #[non_exhaustive]
    enum NonExhaustiveAdt {
        A,
        #[non_exhaustive]
        B,
    }
    fn non_exhaustive_adt() -> NonExhaustiveAdt {
        NonExhaustiveAdt::A
    }

    fn ext_variant_non_exhaustive_c_like_enum() -> ExtVariantNonExhaustiveClikeEnum {
        ExtVariantNonExhaustiveClikeEnum::A
    }

    struct WithDrop;
    impl std::ops::Drop for WithDrop {
        fn drop(&mut self) {
            println!("Dropping WithDrop");
        }
    }
    fn with_drop() -> WithDrop {
        WithDrop
    }

    let _ = unit as usize;
    //~^ fn_to_numeric_cast_any
    let _ = string as usize;
    //~^ fn_to_numeric_cast_any
    let _ = fat_raw_ptr as usize;
    //~^ fn_to_numeric_cast_any
    let _ = ext_variant_non_exhaustive_c_like_enum as usize;
    //~^ fn_to_numeric_cast_any
    let _ = with_drop as usize;
    //~^ fn_to_numeric_cast_any

    // Types like `char` can be cast still have suggestions.
    let _ = c_like_adt as usize;
    //~^ fn_to_numeric_cast_any
    let _ = boolean as usize;
    //~^ fn_to_numeric_cast_any
    let _ = ret_char as usize;
    //~^ fn_to_numeric_cast_any
    let _ = float32 as usize;
    //~^ fn_to_numeric_cast_any
    let _ = float64 as usize;
    //~^ fn_to_numeric_cast_any
    let _ = raw_ptr as usize;
    //~^ fn_to_numeric_cast_any
    let _ = non_exhaustive_adt as usize;
    //~^ fn_to_numeric_cast_any
}

fn main() {}
