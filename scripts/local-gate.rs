#!/usr/bin/env rust-script
//! agent-hub のローカルゲート（push 前に betterleaks と Rust 検証を通す）。
//! GitHub Actions は self-hosted ランナー上で push / pull_request / workflow_dispatch により実行される。
//!
//! ```cargo
//! [package]
//! edition = "2021"
//! ```

#![forbid(unsafe_code)]
#![deny(warnings)]

use std::env;
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, ExitStatus};

const BETTERLEAKS_ENV_TO_REMOVE: [&str; 4] = [
    "BETTERLEAKS_CONFIG",
    "GITLEAKS_CONFIG",
    "BETTERLEAKS_CONFIG_TOML",
    "GITLEAKS_CONFIG_TOML",
];

fn main() -> ExitCode {
    let root = match repo_root() {
        Ok(root) => root,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(128);
        }
    };
    if let Err(error) = env::set_current_dir(&root) {
        eprintln!(
            "error: failed to change directory to {}: {error}",
            root.display()
        );
        return ExitCode::from(1);
    }

    let scripts_dir = root.join("scripts");
    match run_gate(&root, &scripts_dir) {
        Ok(()) => ExitCode::SUCCESS,
        Err(code) => ExitCode::from(code),
    }
}

fn repo_root() -> Result<PathBuf, String> {
    let mut candidates = Vec::new();
    if let Ok(exe) = env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.to_path_buf());
        }
    }
    if let Ok(cwd) = env::current_dir() {
        candidates.push(cwd);
    }

    let mut last_error = "error: unable to locate git repository root".to_string();
    for dir in candidates {
        let output = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["rev-parse", "--show-toplevel"])
            .output();
        match output {
            Ok(output) if output.status.success() => {
                let text = String::from_utf8_lossy(&output.stdout);
                let root = text.trim_end_matches(['\r', '\n']);
                if !root.is_empty() {
                    return Ok(PathBuf::from(root));
                }
            }
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let trimmed = stderr.trim();
                if !trimmed.is_empty() {
                    last_error = trimmed.to_string();
                }
            }
            Err(error) => last_error = format!("error invoking git: {error}"),
        }
    }
    Err(last_error)
}

fn run_gate(root: &Path, scripts_dir: &Path) -> Result<(), u8> {
    println!("[local-gate] betterleaks (git)");
    run_command(
        "betterleaks",
        &[
            "git",
            "--no-banner",
            "--redact",
            "--ignore-gitleaks-allow",
            "--exit-code",
            "1",
            ".",
        ],
        true,
    )?;

    println!("[local-gate] betterleaks (working tree)");
    run_command(
        "betterleaks",
        &[
            "dir",
            "--no-banner",
            "--redact",
            "--ignore-gitleaks-allow",
            "--exit-code",
            "1",
            ".",
        ],
        true,
    )?;

    println!("[local-gate] cargo fmt");
    run_command(
        "cargo",
        &["fmt", "--manifest-path", "collector/Cargo.toml", "--check"],
        false,
    )?;

    println!("[local-gate] cargo clippy");
    run_command(
        "cargo",
        &[
            "clippy",
            "--manifest-path",
            "collector/Cargo.toml",
            "--all-targets",
            "--locked",
            "--",
            "-D",
            "warnings",
        ],
        false,
    )?;

    println!("[local-gate] cargo test");
    run_command(
        "cargo",
        &[
            "test",
            "--manifest-path",
            "collector/Cargo.toml",
            "--locked",
        ],
        false,
    )?;

    if root.join("tools/public-sync/Cargo.toml").is_file() {
        println!("[local-gate] public-sync fmt/clippy/test");
        run_command(
            "cargo",
            &[
                "fmt",
                "--manifest-path",
                "tools/public-sync/Cargo.toml",
                "--check",
            ],
            false,
        )?;
        run_command(
            "cargo",
            &[
                "clippy",
                "--manifest-path",
                "tools/public-sync/Cargo.toml",
                "--all-targets",
                "--locked",
                "--",
                "-D",
                "warnings",
            ],
            false,
        )?;
        run_command(
            "cargo",
            &[
                "test",
                "--manifest-path",
                "tools/public-sync/Cargo.toml",
                "--locked",
            ],
            false,
        )?;
    } else {
        println!(
            "[local-gate] tools/public-sync absent (public template); skipping public-sync checks"
        );
    }

    if root.join("state/current.json").is_file() {
        println!("[local-gate] tier1 architecture freshness check");
        run_command(
            "cargo",
            &[
                "run",
                "--quiet",
                "--locked",
                "--manifest-path",
                "collector/Cargo.toml",
                "--",
                "--render-arch",
                "--hub",
                ".",
                "--check",
            ],
            false,
        )?;
    } else {
        println!(
            "[local-gate] state/current.json absent (public template); skipping tier1 architecture freshness check"
        );
    }

    println!("[local-gate] workflow SHA pin consistency");
    let rust_checker = scripts_dir.join("check-workflow-sha-drift.rs");
    let sh_checker = scripts_dir.join("check-workflow-sha-drift.sh");
    let (program, checker) = if rust_checker.is_file() {
        ("rust-script", rust_checker)
    } else if sh_checker.is_file() {
        ("bash", sh_checker)
    } else {
        eprintln!("error: workflow SHA pin checker absent (expected check-workflow-sha-drift.rs or .sh)");
        return Err(1);
    };
    let mut command = Command::new(program);
    command.arg(&checker);
    match command.status() {
        Ok(status) if status.success() => {}
        Ok(status) => return Err(exit_status_code(status)),
        Err(error) => {
            eprintln!(
                "error: failed to execute {program} {}: {error}",
                checker.display()
            );
            return Err(127);
        }
    }

    println!("[local-gate] ok");
    Ok(())
}

fn run_command(program: &str, args: &[&str], remove_betterleaks_env: bool) -> Result<(), u8> {
    let mut command = Command::new(program);
    if remove_betterleaks_env {
        for key in BETTERLEAKS_ENV_TO_REMOVE {
            command.env_remove(key);
        }
    }
    command.args(args);
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(exit_status_code(status)),
        Err(error) => {
            eprintln!("error: failed to execute {program}: {error}");
            if error.kind() == std::io::ErrorKind::NotFound {
                Err(127)
            } else {
                Err(1)
            }
        }
    }
}

fn exit_status_code(status: ExitStatus) -> u8 {
    if let Some(code) = status.code() {
        return (code & 0xff) as u8;
    }
    #[cfg(unix)]
    {
        status
            .signal()
            .map_or(1, |signal| ((128 + signal) & 0xff) as u8)
    }
    #[cfg(not(unix))]
    {
        1
    }
}
