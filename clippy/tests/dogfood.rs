//! This test is a part of quality control and makes clippy eat what it produces. Awesome lints and
//! long error messages
//!
//! See [Eating your own dog food](https://en.wikipedia.org/wiki/Eating_your_own_dog_food) for context

#![feature(exit_status_error)]
#![warn(rust_2018_idioms, unused_lifetimes)]

use std::io::{self, IsTerminal as _};
use std::path::PathBuf;
use std::process::Command;
use test_utils::IS_RUSTC_TEST_SUITE;
use ui_test::Args;

mod test_utils;

fn main() {
    if IS_RUSTC_TEST_SUITE {
        return;
    }

    let args = Args::test().unwrap();

    if args.list {
        if !args.ignored {
            println!("dogfood: test");
        }
    } else if !args.skip.iter().any(|arg| arg == "dogfood") {
        dogfood();
    }
}

fn dogfood() {
    let mut root_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    root_dir.pop();

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_cargo-clippy"));
    cmd.current_dir(root_dir)
        .envs([
            ("CARGO_BUILD_WARNINGS", "deny"),
            ("CARGO_INCREMENTAL", "0"),
            // Disable debuginfo to generate less data in the target dir
            ("CARGO_PROFILE_DEV_DEBUG", "none"),
        ])
        .args(["clippy", "--workspace", "--all-targets", "--all-features"]);
    if !io::stdout().is_terminal() {
        cmd.arg("-q");
    }
    if let Ok(dogfood_args) = std::env::var("__CLIPPY_DOGFOOD_ARGS") {
        for arg in dogfood_args.split_whitespace() {
            cmd.arg(arg);
        }
    }
    if !cfg!(feature = "internal") {
        // running a clippy built without internal lints on the clippy source
        // that contains e.g. `allow(clippy::symbol_as_str)`
        cmd.args(["--", "-A", "unknown_lints"]);
    }
    cmd.status().unwrap().exit_ok().unwrap();
}
