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

mod issue18214 {
    use std::cmp::Ordering;

    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    struct Left;

    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    struct Right;

    impl PartialEq<Right> for Left {
        fn eq(&self, _: &Right) -> bool {
            false
        }
    }

    impl PartialOrd<Right> for Left {
        fn partial_cmp(&self, _: &Right) -> Option<Ordering> {
            None
        }
    }

    fn nan_floats() {
        let (left, right) = (f32::NAN, 1.0);
        let lg = left < right || left > right;
        let gl = left > right || left < right;
        let (left, right) = (f64::NAN, 1.0);
        let lg = left < right || left > right;
        let gl = left > right || left < right;
    }

    fn different_ord_types() {
        let left = Left;
        let right = Right;
        let lg = left < right || left > right; // false || false = false
        let gl = left > right || left < right; // false || false = false
        let ne = left != right; // !eq(left, right) = true
    }
}
