//@compile-flags: --test
#![warn(clippy::unreachable)]

fn main() {
    let a = Some(0);

    match a {
        Some(_) => {},
        None => unreachable!(),
        //~^ unreachable
    }
}

#[test]
fn test() {
    let a = Some(0);

    match a {
        Some(_) => {},
        None => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    // should not lint in `#[cfg(test)]` modules
    #[test]
    fn test() {
        let a = Some(0);

        match a {
            Some(_) => {},
            None => unreachable!(),
        }
    }

    fn other() {
        let a = Some(0);

        match a {
            Some(_) => {},
            None => unreachable!(),
        }
    }
}
