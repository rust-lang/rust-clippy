//@compile-flags: --test
#![warn(clippy::panic, clippy::todo, clippy::unimplemented, clippy::unreachable)]
use std::panic::panic_any;

fn main() {
    enum Enam {
        A,
    }
    let a = Enam::A;
    match a {
        Enam::A => {},
        _ => panic!(""),
        //~^ panic
    }
}

fn issue_13292() {
    panic_any("should lint")
    //~^ panic
}

fn prod_code_macros_still_linted() {
    todo!();
    //~^ todo

    unimplemented!();
    //~^ unimplemented

    unreachable!();
    //~^ unreachable
}

#[test]
fn lonely_test() {
    enum Enam {
        A,
    }
    let a = Enam::A;
    match a {
        Enam::A => {},
        _ => panic!(""),
    }
    todo!();
    unimplemented!();
    unreachable!();
}

#[cfg(test)]
mod tests {
    // should not lint in `#[cfg(test)]` modules
    #[test]
    fn test_fn() {
        enum Enam {
            A,
        }
        let a = Enam::A;
        match a {
            Enam::A => {},
            _ => panic!(""),
        }

        bar();

        todo!();
        unimplemented!();
        unreachable!();
    }

    fn bar() {
        enum Enam {
            A,
        }
        let a = Enam::A;
        match a {
            Enam::A => {},
            _ => panic!(""),
        }
        todo!();
        unimplemented!();
        unreachable!();
    }
}
