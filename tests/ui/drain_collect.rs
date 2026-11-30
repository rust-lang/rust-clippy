#![deny(clippy::drain_collect)]

use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

fn binaryheap(b: &mut BinaryHeap<i32>) -> BinaryHeap<i32> {
    b.drain().collect()
    //~^ drain_collect
}

fn binaryheap_dont_lint(b: &mut BinaryHeap<i32>) -> HashSet<i32> {
    b.drain().collect()
}

fn hashmap(b: &mut HashMap<i32, i32>) -> HashMap<i32, i32> {
    b.drain().collect()
    //~^ drain_collect
}

fn hashmap_dont_lint(b: &mut HashMap<i32, i32>) -> Vec<(i32, i32)> {
    b.drain().collect()
}

fn hashset(b: &mut HashSet<i32>) -> HashSet<i32> {
    b.drain().collect()
    //~^ drain_collect
}

fn hashset_dont_lint(b: &mut HashSet<i32>) -> Vec<i32> {
    b.drain().collect()
}

fn vecdeque(b: &mut VecDeque<i32>) -> VecDeque<i32> {
    b.drain(..).collect()
    //~^ drain_collect
}

fn vecdeque_dont_lint(b: &mut VecDeque<i32>) -> HashSet<i32> {
    b.drain(..).collect()
}

fn vec(b: &mut Vec<i32>) -> Vec<i32> {
    b.drain(..).collect()
    //~^ drain_collect
}

fn vec2(b: &mut Vec<i32>) -> Vec<i32> {
    b.drain(0..).collect()
    //~^ drain_collect
}

fn vec3(b: &mut Vec<i32>) -> Vec<i32> {
    b.drain(..b.len()).collect()
    //~^ drain_collect
}

fn vec4(b: &mut Vec<i32>) -> Vec<i32> {
    b.drain(0..b.len()).collect()
    //~^ drain_collect
}

fn vec_no_reborrow() -> Vec<i32> {
    let mut b = vec![1, 2, 3];
    b.drain(..).collect()
    //~^ drain_collect
}

fn vec_dont_lint(b: &mut Vec<i32>) -> HashSet<i32> {
    b.drain(..).collect()
}

fn string(b: &mut String) -> String {
    b.drain(..).collect()
    //~^ drain_collect
}

fn string_dont_lint(b: &mut String) -> HashSet<char> {
    b.drain(..).collect()
}

fn not_whole_length(v: &mut Vec<i32>) -> Vec<i32> {
    v.drain(1..).collect()
}

struct A;
impl A {
    fn split_off(&mut self, _: usize) {}
}

fn unnecessary_split_off() {
    let mut vec1 = vec![1, 2, 3];

    let vec2: Vec<_> = vec1.split_off(0);
    //~^ drain_collect

    let vec3: Vec<_> = vec1.split_off(1);

    const ZERO: usize = 0;
    let vec4: Vec<_> = vec1.split_off(ZERO);
    //~^ drain_collect
    //
    let vec5: Vec<_> = vec1.split_off(const { 0 });
    //~^ drain_collect
    //
    let zero = 0;
    let vec6: Vec<_> = vec1.split_off(zero);
    //~^ drain_collect

    let mut a = A;
    a.split_off(0);

    let zero = 0;
    let vec6 = vec1.split_off(zero);
    //~^ drain_collect
}

fn main() {}
