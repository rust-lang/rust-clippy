//@check-pass
#![deny(clippy::redundant_clone)]
#![allow(dead_code, clippy::implicit_clone, clippy::uninlined_format_args)]

use std::ffi::OsString;
use std::path::PathBuf;

fn take_path(_: PathBuf) {}
fn take_os(_: OsString) {}

fn path_moved_then_original_used(path: PathBuf) {
    take_path(path.to_path_buf());
    println!("{}", path.display());
}

fn path_clone_mutated_then_original_used(path: PathBuf) {
    path.to_path_buf().push("x");
    println!("{}", path.display());
}

fn os_moved_then_original_used(value: OsString) {
    take_os(value.to_os_string());
    println!("{value:?}");
}

fn main() {}
