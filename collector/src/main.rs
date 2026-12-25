mod arch;
mod collect;
mod filter;
mod model;
mod render;

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: hub-collect [--hub PATH] [--render-arch [--out-dir DIR] [--check]]";

#[derive(Debug, Clone, PartialEq, Eq)]
struct CliConfig {
    hub: PathBuf,
    render_arch: bool,
    out_dir: Option<PathBuf>,
    check_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CliAction {
    Help,
    Run(CliConfig),
}

fn main() -> ExitCode {
    let config = match parse_args_from(env::args().skip(1), env::var_os("HOME")) {
        Ok(CliAction::Help) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(CliAction::Run(config)) => config,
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

fn parse_args_from<I, S>(args: I, home: Option<OsString>) -> Result<CliAction, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut args = args.into_iter().map(Into::into);
    let mut hub: Option<PathBuf> = None;
    let mut render_arch = false;
    let mut out_dir = None;
    let mut check_only = false;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--hub" | "--hub-root" => {
                let value = args.next().ok_or("--hub requires a path")?;
                if value.is_empty() {
                    return Err("--hub requires a non-empty path".to_string());
                }
                hub = Some(PathBuf::from(value));
            }
            "--render-arch" => render_arch = true,
            "--out-dir" => {
                let value = args.next().ok_or("--out-dir requires a path")?;
                if value.is_empty() {
                    return Err("--out-dir requires a non-empty path".to_string());
                }
                out_dir = Some(PathBuf::from(value));
            }
            "--check" => check_only = true,
            "-h" | "--help" => return Ok(CliAction::Help),
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    if (out_dir.is_some() || check_only) && !render_arch {
        return Err("--out-dir and --check require --render-arch".to_string());
    }

    let hub = match hub {
        Some(path) => path,
        None => {
            let home_dir = home
                .filter(|v| !v.is_empty())
                .ok_or_else(|| "HOME is unset or empty; pass --hub PATH".to_string())?;
            PathBuf::from(home_dir).join("agent-hub")
        }
    };

    Ok(CliAction::Run(CliConfig {
        hub,
        render_arch,
        out_dir,
        check_only,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_fails_closed_when_home_missing_or_empty_without_hub() {
        let missing = parse_args_from::<[&str; 0], &str>([], None).unwrap_err();
        assert!(missing.contains("HOME"));

        let empty = parse_args_from::<[&str; 0], &str>([], Some(OsString::new())).unwrap_err();
        assert!(empty.contains("HOME"));
    }

    #[test]
    fn parse_args_uses_home_default_and_explicit_hub() {
        let action =
            parse_args_from::<[&str; 0], &str>([], Some(OsString::from("/home/tester"))).unwrap();
        assert_eq!(
            action,
            CliAction::Run(CliConfig {
                hub: PathBuf::from("/home/tester/agent-hub"),
                render_arch: false,
                out_dir: None,
                check_only: false,
            })
        );

        let explicit = parse_args_from(["--hub", "/srv/hub"], None).unwrap();
        assert_eq!(
            explicit,
            CliAction::Run(CliConfig {
                hub: PathBuf::from("/srv/hub"),
                render_arch: false,
                out_dir: None,
                check_only: false,
            })
        );
    }

    #[test]
    fn parse_args_rejects_empty_paths_and_misused_flags() {
        assert!(parse_args_from(["--hub", ""], Some(OsString::from("/home/tester"))).is_err());
        assert!(parse_args_from(
            ["--render-arch", "--out-dir", ""],
            Some(OsString::from("/home/tester"))
        )
        .is_err());
        assert!(parse_args_from(["--check"], Some(OsString::from("/home/tester"))).is_err());
        assert!(parse_args_from(
            ["--out-dir", "/tmp/out"],
            Some(OsString::from("/home/tester"))
        )
        .is_err());
        assert_eq!(parse_args_from(["--help"], None).unwrap(), CliAction::Help);
    }
}
