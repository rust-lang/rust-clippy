//@aux-build: proc_macros.rs
#![warn(clippy::manual_is_multiple_of)]

fn main() {}

#[clippy::msrv = "1.87"]
fn f(a: u64, b: u64) {
    let _ = a % b == 0; //~ manual_is_multiple_of
    let _ = (a + 1) % (b + 1) == 0; //~ manual_is_multiple_of
    let _ = a % b != 0; //~ manual_is_multiple_of
    let _ = (a + 1) % (b + 1) != 0; //~ manual_is_multiple_of

    let _ = a % b > 0; //~ manual_is_multiple_of
    let _ = 0 < a % b; //~ manual_is_multiple_of

    proc_macros::external! {
        let a: u64 = 23424;
        let _ = a % 4096 == 0;
    }
}

#[clippy::msrv = "1.86"]
fn g(a: u64, b: u64) {
    let _ = a % b == 0;
}

fn needs_deref(a: &u64, b: &u64) {
    let _ = a % b == 0; //~ manual_is_multiple_of
}

fn closures(a: u64, b: u64) {
    // Do not lint, types are ambiguous at this point
    let cl = |a, b| a % b == 0;
    let _ = cl(a, b);

    // Do not lint, types are ambiguous at this point
    let cl = |a: _, b: _| a % b == 0;
    let _ = cl(a, b);

    // Type of `a` is enough
    let cl = |a: u64, b| a % b == 0; //~ manual_is_multiple_of
    let _ = cl(a, b);

    // Type of `a` is enough
    let cl = |a: &u64, b| a % b == 0; //~ manual_is_multiple_of
    let _ = cl(&a, b);

    // Type of `b` is not enough
    let cl = |a, b: u64| a % b == 0;
    let _ = cl(&a, b);
}

fn any_rem<T: std::ops::Rem<Output = u32>>(a: T, b: T) {
    // An arbitrary `Rem` implementation should not lint
    let _ = a % b == 0;
}

mod issue15103 {
    fn foo() -> Option<u64> {
        let mut n: u64 = 150_000_000;

        (2..).find(|p| {
            while n % p == 0 {
                //~^ manual_is_multiple_of
                n /= p;
            }
            n <= 1
        })
    }

    const fn generate_primes<const N: usize>() -> [u64; N] {
        let mut result = [0; N];
        if N == 0 {
            return result;
        }
        result[0] = 2;
        if N == 1 {
            return result;
        }
        let mut idx = 1;
        let mut p = 3;
        while idx < N {
            let mut j = 0;
            while j < idx && p % result[j] != 0 {
                j += 1;
            }
            if j == idx {
                result[idx] = p;
                idx += 1;
            }
            p += 1;
        }
        result
    }

    fn bar() -> u32 {
        let d = |n: u32| -> u32 { (1..=n / 2).filter(|i| n % i == 0).sum() };
        //~^ manual_is_multiple_of

        let d = |n| (1..=n / 2).filter(|i| n % i == 0).sum();
        (1..1_000).filter(|&i| i == d(d(i)) && i != d(i)).sum()
    }
}

fn wrongly_unmangled_macros(a: u32, b: u32) {
    struct Wrapper(u32);
    let a = Wrapper(a);
    let b = Wrapper(b);
    macro_rules! dot_0 {
        ($x:expr) => {
            $x.0
        };
    }

    if dot_0!(a) % dot_0!(b) == 0 {
        //~^ manual_is_multiple_of
        todo!()
    }
}

fn issue16537(v: u64) {
    let _ = v % 2 == 0;
    let _ = (v + 1) % 2 == 0;
    let _ = v % 2 != 0;
    let _ = (v + 1) % 2 != 0;

    let _ = v % 2 > 0;
    let _ = 0 < v % 2;
}

fn issue18110() {
    // tuple
    let (a, b) = (1_u32, 2);
    let _ = a % b == 0; //~ manual_is_multiple_of
    let _ = b % a == 0;

    // nesting
    let (c, (d, e)) = (1_u32, (2, 3));
    let _ = c % d == 0; //~ manual_is_multiple_of
    let _ = d % e == 0;

    // certain type before ..
    let (f, .., g) = (1_u32, 2, 3);
    let _ = f % g == 0; //~ manual_is_multiple_of
    let _ = g % f == 0;

    // certain type after ..
    let (h, .., i) = (1, 2, 3_u32);
    let _ = i % h == 0; //~ manual_is_multiple_of
    let _ = h % i == 0;

    // variable with explicit type
    let pair: (u32, u32) = (1, 2);
    let ((j, k), l) = (pair, 3);
    let _ = j % k == 0; //~ manual_is_multiple_of
    let _ = k % j == 0; //~ manual_is_multiple_of
    let _ = j % l == 0; //~ manual_is_multiple_of
    let _ = k % l == 0; //~ manual_is_multiple_of
    let _ = l % j == 0;
    let _ = l % k == 0;

    // function
    fn make_pair() -> (u32, u32) {
        (1, 2)
    }
    let ((m, n), o) = (make_pair(), 3);
    let _ = m % n == 0; //~ manual_is_multiple_of
    let _ = n % m == 0; //~ manual_is_multiple_of
    let _ = m % o == 0; //~ manual_is_multiple_of
    let _ = n % o == 0; //~ manual_is_multiple_of
    let _ = o % m == 0;
    let _ = o % n == 0;

    // ref
    let ((p, q), r) = (&pair, 3);
    let _ = p % q == 0; //~ manual_is_multiple_of
    let _ = q % p == 0; //~ manual_is_multiple_of
    let _ = p % r == 0; //~ manual_is_multiple_of
    let _ = q % r == 0; //~ manual_is_multiple_of
    let _ = r % p == 0;
    let _ = r % q == 0;

    // tuple params
    fn tuple_param((a, b): (u32, u32)) -> bool {
        a % b == 0 //~ manual_is_multiple_of
    }
    tuple_param((1, 2));

    // closures
    let s = |(x, y): (u32, u32)| x % y == 0; //~ manual_is_multiple_of
    let t = |(x, y)| x % y == 0;
    s((1, 2));
    t((1, 2));
}
