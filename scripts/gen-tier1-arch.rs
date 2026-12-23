#!/usr/bin/env rust-script
//! Thin wrapper around `hub-collect --render-arch` for regenerating or checking
//! Tier 1 Private Hub architecture artifacts from `state/current.json`.
//!
//! Single source of truth lives in `collector/src/arch.rs`.
//!
//! ```cargo
//! [package]
//! edition = "2021"
//! ```

#![forbid(unsafe_code)]
#![deny(warnings)]

use std::env;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    let mut hub_root = PathBuf::from(".");
    let mut forwarded = Vec::new();
    let mut i = 0;

    while i < raw_args.len() {
        match raw_args[i].as_str() {
            "--hub-root" | "--hub" => {
                let Some(value) = raw_args.get(i + 1) else {
                    eprintln!("error: {} requires a path", raw_args[i]);
                    return ExitCode::from(2);
                };
                hub_root = PathBuf::from(value);
                i += 2;
            }
            "-h" | "--help" => {
                println!(
                    "Usage: gen-tier1-arch.rs [--hub-root DIR] [--out-dir DIR] [--check]\n\
                     Delegates to `hub-collect --render-arch` (collector/src/arch.rs)."
                );
                return ExitCode::SUCCESS;
            }
            other => {
                forwarded.push(other.to_string());
                i += 1;
            }
        }
    }

    let manifest = hub_root.join("collector").join("Cargo.toml");
    let mut cmd = Command::new("cargo");
    cmd.args(["run", "--quiet", "--locked", "--manifest-path"])
        .arg(&manifest)
        .args(["--", "--render-arch", "--hub"])
        .arg(&hub_root)
        .args(&forwarded);

    match cmd.status() {
        Ok(status) => match status.code() {
            Some(0) => ExitCode::SUCCESS,
            Some(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
            None => ExitCode::FAILURE,
        },
        Err(error) => {
            eprintln!("error invoking cargo ({}): {error}", manifest.display());
            ExitCode::FAILURE
        }
    }
}
