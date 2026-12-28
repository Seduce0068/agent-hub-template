#!/usr/bin/env rust-script
//! Monitor Seduce0068/workflows reusable-workflow SHA pin consistency and drift.
//! Default (offline): verifies every Seduce0068/workflows pin in .github/workflows/*.yml
//!   is a full 40-hex commit SHA and that all pins match each other.
//! --remote: additionally queries GitHub via `gh api` to check if the pinned SHA
//!   has drifted behind Seduce0068/workflows@master.
//!
//! ```cargo
//! [package]
//! edition = "2021"
//! ```

#![forbid(unsafe_code)]
#![deny(warnings)]

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const REF_PREFIX: &[u8] = b"Seduce0068/workflows/.github/workflows/";
const WORKFLOWS_DIR: &str = ".github/workflows";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let program = args
        .first()
        .map(String::as_str)
        .unwrap_or("check-workflow-sha-drift.rs");
    let mut remote = false;

    for arg in args.iter().skip(1) {
        match arg.as_str() {
            "--remote" => remote = true,
            "-h" | "--help" => {
                println!("Usage: {program} [--remote]");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("error: unknown argument: {other}");
                return ExitCode::from(2);
            }
        }
    }

    let root = match repo_root() {
        Ok(root) => root,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(128);
        }
    };

    let mut files = Vec::new();
    collect_files(&root.join(WORKFLOWS_DIR), &mut files);
    files.sort();

    let mut unpinned = Vec::new();
    let mut pins = Vec::new();
    for file in files {
        let Ok(data) = fs::read(&file) else {
            continue;
        };
        unpinned.extend(extract_tokens(&data, false));
        pins.extend(extract_tokens(&data, true));
    }

    if !unpinned.is_empty() && unpinned.len() != pins.len() {
        eprintln!(
            "[workflow-sha-drift][ERROR] unpinned Seduce0068/workflows reference detected (missing @<sha>)"
        );
        return ExitCode::from(1);
    }
    if pins.is_empty() {
        println!("[workflow-sha-drift] no Seduce0068/workflows pins found");
        return ExitCode::SUCCESS;
    }

    let mut seen_shas = BTreeSet::new();
    let mut bad_pins = false;
    for reference in &pins {
        let sha = reference.rsplit_once('@').map_or("", |(_, sha)| sha);
        if is_full_sha(sha) {
            seen_shas.insert(sha.to_string());
        } else {
            eprintln!("[workflow-sha-drift][ERROR] non-SHA pin detected: {reference}");
            bad_pins = true;
        }
    }
    if bad_pins {
        return ExitCode::from(1);
    }

    if seen_shas.len() > 1 {
        eprintln!(
            "[workflow-sha-drift][ERROR] inconsistent Seduce0068/workflows SHA pins across .github/workflows/:"
        );
        for sha in &seen_shas {
            eprintln!("  {sha}");
        }
        return ExitCode::from(1);
    }

    let pinned_sha = seen_shas.iter().next().map(String::as_str).unwrap_or("");
    println!("[workflow-sha-drift] local pins consistent: {pinned_sha}");

    if remote {
        remote_check(pinned_sha)
    } else {
        ExitCode::SUCCESS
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

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        match entry.file_type() {
            Ok(file_type) if file_type.is_dir() => collect_files(&path, out),
            Ok(file_type) if file_type.is_file() => out.push(path),
            _ => {}
        }
    }
}

fn extract_tokens(data: &[u8], pinned: bool) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut index = 0usize;

    while index + REF_PREFIX.len() <= data.len() {
        if &data[index..index + REF_PREFIX.len()] == REF_PREFIX {
            let path_start = index + REF_PREFIX.len();
            let mut path_end = path_start;
            while path_end < data.len() && !is_path_delimiter(data[path_end]) {
                path_end += 1;
            }
            if path_end > path_start {
                if !pinned {
                    tokens.push(String::from_utf8_lossy(&data[index..path_end]).into_owned());
                    index = path_end;
                    continue;
                }
                if path_end < data.len() && data[path_end] == b'@' {
                    let sha_start = path_end + 1;
                    let mut sha_end = sha_start;
                    while sha_end < data.len() && !is_sha_delimiter(data[sha_end]) {
                        sha_end += 1;
                    }
                    if sha_end > sha_start {
                        tokens.push(String::from_utf8_lossy(&data[index..sha_end]).into_owned());
                        index = sha_end;
                        continue;
                    }
                }
            }
        }
        index += 1;
    }
    tokens
}

fn is_regex_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

fn is_path_delimiter(byte: u8) -> bool {
    is_regex_space(byte) || matches!(byte, b'@' | b'#' | b'"' | b'\'')
}

fn is_sha_delimiter(byte: u8) -> bool {
    is_regex_space(byte) || matches!(byte, b'#' | b'"' | b'\'')
}

fn is_full_sha(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn command_exists(name: &str) -> bool {
    if name.contains('/') {
        return is_executable_file(Path::new(name));
    }
    let Some(path) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path).any(|dir| is_executable_file(&dir.join(name)))
}

fn is_executable_file(path: &Path) -> bool {
    match fs::metadata(path) {
        Ok(metadata) => metadata.is_file() && metadata.permissions().mode() & 0o111 != 0,
        Err(_) => false,
    }
}

fn remote_check(pinned_sha: &str) -> ExitCode {
    if !command_exists("gh") {
        eprintln!("[workflow-sha-drift][ERROR] --remote requires gh CLI");
        return ExitCode::from(2);
    }

    let output = Command::new("gh")
        .args([
            "api",
            "repos/Seduce0068/workflows/git/ref/heads/master",
            "--jq",
            ".object.sha",
        ])
        .output();
    let output = match output {
        Ok(output) => output,
        Err(error) => {
            eprintln!("[workflow-sha-drift][ERROR] failed to invoke gh: {error}");
            return ExitCode::from(1);
        }
    };

    if !output.status.success() {
        let _ = std::io::stderr().write_all(&output.stderr);
        let code = output.status.code().unwrap_or(1);
        return ExitCode::from((code & 0xff) as u8);
    }

    let raw_upstream = String::from_utf8_lossy(&output.stdout);
    let upstream = raw_upstream.trim_end_matches('\n');
    if !is_full_sha(upstream) {
        let shown = if upstream.is_empty() {
            "<empty>"
        } else {
            upstream
        };
        eprintln!("[workflow-sha-drift][ERROR] invalid upstream SHA from GitHub API: {shown}");
        return ExitCode::from(1);
    }
    if pinned_sha != upstream {
        eprintln!("[workflow-sha-drift][DRIFT] pinned={pinned_sha} upstream(master)={upstream}");
        return ExitCode::from(1);
    }
    println!("[workflow-sha-drift] up to date with Seduce0068/workflows@master ({upstream})");
    ExitCode::SUCCESS
}
