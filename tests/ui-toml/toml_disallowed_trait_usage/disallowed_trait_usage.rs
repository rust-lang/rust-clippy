//@aux-build:../../ui/auxiliary/proc_macros.rs
#![warn(clippy::disallowed_trait_usage)]
#![allow(clippy::io_other_error)]

use std::path::{Path, PathBuf};

macro_rules! passthrough {
    ($($tokens:tt)+) => { $($tokens)+ }
}

macro_rules! log_wrapper {
    ($($arg:tt)*) => { println!($($arg)*) }
}

trait MyTrait {
    fn do_thing(&self) -> i32;
}

trait MyOtherTrait {
    fn other_thing(&self);
}

struct MyStruct;

impl MyTrait for MyStruct {
    fn do_thing(&self) -> i32 {
        42
    }
}

impl MyOtherTrait for MyStruct {
    fn other_thing(&self) {}
}

impl std::fmt::Debug for MyStruct {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MyStruct")
    }
}

struct OtherStruct;

impl MyTrait for OtherStruct {
    fn do_thing(&self) -> i32 {
        99
    }
}

trait ConstGeneric<const N: usize> {}

#[derive(Clone)]
struct ImplsConstGeneric;

impl ConstGeneric<1> for ImplsConstGeneric {}

impl ConstGeneric<2> for String {}

async fn awaits() {
    // Should trigger: `.await` calls `IntoFuture::into_future`
    std::future::ready(1).await;
    //~^ disallowed_trait_usage

    // Should NOT trigger: `.await` of a type that is not in config
    async {}.await;
}

fn main() {
    // === Concrete `type` matching ===

    // Should trigger: Debug formatting of i32
    println!("{:?}", 42_i32);
    //~^ disallowed_trait_usage

    // Should trigger: Debug formatting of PathBuf
    let path = PathBuf::from("/tmp");
    println!("{path:?}");
    //~^ disallowed_trait_usage

    // Should trigger: Debug formatting of &Path (references are peeled)
    let path_ref: &Path = path.as_path();
    println!("{path_ref:?}");
    //~^ disallowed_trait_usage

    // Should trigger: Debug formatting of i32 via format!
    let _ = format!("{:?}", 0_i32);
    //~^ disallowed_trait_usage

    // Should trigger twice: Debug formatting of PathBuf, and `fmt::Write` of String via write!
    use std::fmt::Write;
    let mut buf = String::new();
    write!(buf, "{path:?}").ok();
    //~^ disallowed_trait_usage
    //~| disallowed_trait_usage

    // Should trigger: custom trait method call on custom type
    let my = MyStruct;
    my.do_thing();
    //~^ disallowed_trait_usage

    // Should trigger: custom trait method call via reference
    let my_ref = &MyStruct;
    my_ref.do_thing();
    //~^ disallowed_trait_usage

    // Should NOT trigger: Display formatting of i32 (only Debug is disallowed)
    println!("{}", 42_i32);

    // Should NOT trigger: Debug formatting of String (not in config)
    let s = String::from("hello");
    println!("{s:?}");

    // Should NOT trigger: same custom trait on a different type (OtherStruct not in config)
    let other = OtherStruct;
    other.do_thing();

    // === `implements` matching ===

    // Should trigger: Debug formatting of std::io::Error (implements std::error::Error)
    let err = std::io::Error::new(std::io::ErrorKind::NotFound, "gone");
    println!("{err:?}");
    //~^ disallowed_trait_usage

    // Should trigger: Debug formatting of Error via format!
    let _ = format!("{:?}", std::io::Error::new(std::io::ErrorKind::Other, "oops"));
    //~^ disallowed_trait_usage

    // Should NOT trigger: Display formatting of Error (only Debug is disallowed)
    println!("{err}");

    // Should trigger: Debug formatting of MyStruct (implements MyTrait, which is in `implements`
    // config)
    println!("{my:?}");
    //~^ disallowed_trait_usage

    // === `implements` with generic traits ===

    // Should trigger: String implements `AsRef<T>` for several `T`.
    // It also implements `ConstGeneric`, but `AsRef` is listed first.
    let _ = s.clone();
    //~^ disallowed_trait_usage

    // Should trigger: implements `ConstGeneric<1>`
    let _ = ImplsConstGeneric.clone();
    //~^ disallowed_trait_usage

    // Should NOT trigger: Option<String> implements `AsRef<T>` for no `T`
    let _ = Some(String::new()).clone();

    // === Empty `types` ===

    // Should trigger: `ToString` of std::io::Error (implements std::error::Error)
    let _ = err.to_string();
    //~^ disallowed_trait_usage

    // Should NOT trigger: `ToString` of i32 (`types` is empty, and i32 doesn't implement Error)
    let _ = 42_i32.to_string();

    // === Unscoped entries: every type ===

    // Should trigger once: Pointer formatting is disallowed for every type, and a later entry
    // disallows it for i32 again
    println!("{:p}", &42_i32);
    //~^ disallowed_trait_usage

    // Should trigger: the formatting traits that have no diagnostic item
    let (int, float) = (1_u8, 1.0_f64);
    println!("{int:b} {float:e} {int:x} {int:o} {float:E} {int:X}");
    //~^ disallowed_trait_usage
    //~| disallowed_trait_usage
    //~| disallowed_trait_usage
    //~| disallowed_trait_usage
    //~| disallowed_trait_usage
    //~| disallowed_trait_usage

    // Should trigger: MyOtherTrait is disallowed for every type, with no reason given
    my.other_thing();
    //~^ disallowed_trait_usage

    // === Desugared uses and operators ===

    // Should trigger: a `for` loop calls `IntoIterator::into_iter`
    let map = std::collections::HashMap::<i32, i32>::new();
    for _ in &map {}
    //~^ disallowed_trait_usage

    // Should NOT trigger: a `for` loop over a type that is not in config
    for _ in 0..3 {}

    // Should trigger: `==` calls `PartialEq::eq`
    let other_path = PathBuf::from("/other");
    let _ = path == other_path;
    //~^ disallowed_trait_usage

    // Should trigger: indexing calls `Index::index`
    let _ = map[&0];
    //~^ disallowed_trait_usage

    // Should NOT trigger: an operator on a primitive type is not a method call
    let _ = 1.0_f32 == 2.0_f32;

    // === Other ways of calling ===

    // Should trigger: a format macro inside a local macro that wraps it
    log_wrapper!("{path:?}");
    //~^ disallowed_trait_usage

    // Should trigger: a format macro in the arguments of another macro
    let _ = dbg!(format!("{path:?}"));
    //~^ disallowed_trait_usage

    // Should trigger: method call inside a local macro
    passthrough! { my.do_thing() };
    //~^ disallowed_trait_usage

    // Should trigger: local code inside `cfg_select!`
    cfg_select! {
        any() => {
            other.do_thing();
        },
        _ => {
            my.do_thing();
            //~^ disallowed_trait_usage
        },
    }

    // Should trigger: fully qualified calls
    MyTrait::do_thing(&my);
    //~^ disallowed_trait_usage
    <MyStruct as MyTrait>::do_thing(&my);
    //~^ disallowed_trait_usage
    MyStruct::do_thing(&my);
    //~^ disallowed_trait_usage

    // Should trigger: function pointer to a disallowed trait method
    let _ = <MyStruct as MyTrait>::do_thing;
    //~^ disallowed_trait_usage

    // Should trigger: method call through auto-deref of a smart pointer
    Box::new(MyStruct).do_thing();
    //~^ disallowed_trait_usage
    std::rc::Rc::new(MyStruct).do_thing();
    //~^ disallowed_trait_usage

    // Should trigger once: `std::fmt::Error` is in `types` and implements `std::error::Error`
    println!("{:?}", std::fmt::Error);
    //~^ disallowed_trait_usage

    // Should NOT trigger: fully qualified call on a type that is not in config
    MyTrait::do_thing(&other);

    // Should NOT trigger: code from an external macro
    proc_macros::external! {
        let my = MyStruct;
        my.do_thing();
        MyTrait::do_thing(&my);
    }
}
