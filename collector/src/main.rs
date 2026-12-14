mod arch;
mod collect;
mod filter;
mod model;
mod render;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Debug, Clone)]
struct CliConfig {
    hub: PathBuf,
    render_arch: bool,
    out_dir: Option<PathBuf>,
    check_only: bool,
}

fn main() -> ExitCode {
    let config = match parse_args() {
        Ok(config) => config,
        Err(message) => {
            eprintln!("hub-collect: {message}");
            return ExitCode::FAILURE;
        }
    };

    if config.render_arch {
        return run_render_arch(&config);
    }

    let snapshot = collect::snapshot();
    if let Err(message) = render::write_all(&config.hub, &snapshot) {
        eprintln!("hub-collect: {message}");
        return ExitCode::FAILURE;
    }
    println!(
        "hub-collect: updated hub (repos={}, failed_units={}, arch_files=3)",
        snapshot.repos.len(),
        snapshot.systemd.failed_units.len()
    );
    ExitCode::SUCCESS
}

fn run_render_arch(config: &CliConfig) -> ExitCode {
    let snapshot = match arch::load_state(&config.hub) {
        Ok(snapshot) => snapshot,
        Err(message) => {
            eprintln!("hub-collect: {message}");
            return ExitCode::FAILURE;
        }
    };
    let out_dir = config
        .out_dir
        .clone()
        .unwrap_or_else(|| config.hub.join("architecture"));

    if config.check_only {
        match arch::check_architecture(&out_dir, &snapshot) {
            Ok(count) => {
                println!(
                    "OK: {count} Tier 1 artifacts up-to-date (tools={}, timers={}, failed={})",
                    arch::PC_BRIDGE_TOOLS.len(),
                    snapshot.systemd.active_timers,
                    snapshot.systemd.failed_units.len()
                );
                ExitCode::SUCCESS
            }
            Err(message) => {
                eprintln!("FAIL: {message}");
                ExitCode::FAILURE
            }
        }
    } else {
        match arch::write_architecture(&out_dir, &snapshot) {
            Ok(count) => {
                println!(
                    "GENERATED: {count} Tier 1 files in {} (tools={}, timers={}, failed={})",
                    out_dir.display(),
                    arch::PC_BRIDGE_TOOLS.len(),
                    snapshot.systemd.active_timers,
                    snapshot.systemd.failed_units.len()
                );
                ExitCode::SUCCESS
            }
            Err(message) => {
                eprintln!("hub-collect: {message}");
                ExitCode::FAILURE
            }
        }
    }
}

fn parse_args() -> Result<CliConfig, String> {
    let mut args = env::args().skip(1);
    let mut hub = env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("agent-hub");
    let mut render_arch = false;
    let mut out_dir = None;
    let mut check_only = false;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--hub" | "--hub-root" => {
                let value = args.next().ok_or("--hub requires a path")?;
                hub = PathBuf::from(value);
            }
            "--render-arch" => render_arch = true,
            "--out-dir" => {
                let value = args.next().ok_or("--out-dir requires a path")?;
                out_dir = Some(PathBuf::from(value));
            }
            "--check" => check_only = true,
            "-h" | "--help" => {
                println!(
                    "usage: hub-collect [--hub PATH] [--render-arch [--out-dir DIR] [--check]]"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if (out_dir.is_some() || check_only) && !render_arch {
        return Err("--out-dir and --check require --render-arch".to_string());
    }
    Ok(CliConfig {
        hub,
        render_arch,
        out_dir,
        check_only,
    })
}
