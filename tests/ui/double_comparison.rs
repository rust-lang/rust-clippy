fn main() {
    let x = 1;
    let y = 2;
    if x == y || x < y {
        //~^ double_comparisons
        // do something
    }
    if x < y || x == y {
        //~^ double_comparisons
        // do something
    }
    if x == y || x > y {
        //~^ double_comparisons
        // do something
    }
    if x > y || x == y {
        //~^ double_comparisons
        // do something
    }
    if x < y || x > y {
        //~^ double_comparisons
        // do something
    }
    if x > y || x < y {
        //~^ double_comparisons
        // do something
    }
    if x <= y && x >= y {
        //~^ double_comparisons
        // do something
    }
    if x >= y && x <= y {
        //~^ double_comparisons
        // do something
    }
    if x != y && x <= y {
        //~^ double_comparisons
        // do something
    }
    if x <= y && x != y {
        //~^ double_comparisons
        // do something
    }
    if x != y && x >= y {
        //~^ double_comparisons
        // do something
    }
    if x >= y && x != y {
        //~^ double_comparisons
        // do something
    }
}

#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn issue17900(left: f32, right: f32) -> bool {
    !(left < right || left == right)
    //~^ double_comparisons
}

fn issue18214() {
    let (x, y) = (f32::NAN, 1.0);
    let _ = x < y || x > y;
    let _ = x > y || x < y;

    let (x, y) = (f64::NAN, 1.0);
    let _ = x < y || x > y;
    let _ = x > y || x < y;
}

fn cross_type_partial_order() {
    use std::cmp::Ordering;

    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    struct X;

    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    struct Y;

    impl PartialEq<Y> for X {
        fn eq(&self, _: &Y) -> bool {
            false
        }
    }

    impl PartialOrd<Y> for X {
        fn partial_cmp(&self, _: &Y) -> Option<Ordering> {
            None
        }
    }

    let x = X;
    let y = Y;

    // Cannot rewrite to != for different types because Ord requires same type.
    let _ = x < y || x > y;
    let _ = x > y || x < y;

    let _ = x <= y && x >= y;
    //~^ double_comparisons
}

mod eq_expr_value {
    fn different_operands(x: u8, y: u8, z: u8) {
        let _ = x < y || x > z; // no lint: different RHS
        let _ = x > y || z < y; // no lint: different LHS
    }

    fn side_effects(y: u8) {
        fn f() -> u8 {
            0
        }

        let _ = f() < y || f() > y; // no lint: calls are side-effecting
    }

    fn const_folding(x: u8) {
        let _ = x < 2 || x > 1 + 1;
        //~^ double_comparisons
    }
}
