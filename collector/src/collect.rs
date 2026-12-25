use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, Local, SecondsFormat};

use crate::filter;
use crate::model::{Harness, MemoryMcp, Repo, Snapshot, Systemd};

const MAX_WALK_DEPTH: usize = 6;
const MAX_WALK_FILES: u64 = 200_000;
const DEFAULT_COMMAND_TIMEOUT: Duration = Duration::from_secs(5);
const CURL_COMMAND_TIMEOUT: Duration = Duration::from_secs(15);
const COMMAND_POLL_INTERVAL: Duration = Duration::from_millis(20);

#[derive(Debug, PartialEq, Eq)]
enum CommandError {
    SpawnFailed,
    WaitFailed,
    TimedOut,
}

fn run_command_output(cmd: &mut Command) -> Option<Output> {
    run_command_with_timeout(cmd, DEFAULT_COMMAND_TIMEOUT).ok()
}

fn run_command_with_timeout(cmd: &mut Command, timeout: Duration) -> Result<Output, CommandError> {
    let child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| CommandError::SpawnFailed)?;
    wait_child_with_timeout(child, timeout)
}

fn wait_child_with_timeout(mut child: Child, timeout: Duration) -> Result<Output, CommandError> {
    let stdout_reader = child.stdout.take().map(|mut stdout| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            stdout.read_to_end(&mut buf).map(|_| buf)
        })
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                let now = Instant::now();
                if now >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(CommandError::TimedOut);
                }
                let remaining = deadline.saturating_duration_since(now);
                thread::sleep(remaining.min(COMMAND_POLL_INTERVAL));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(CommandError::WaitFailed);
            }
        }
    };

    let stdout = match stdout_reader {
        Some(handle) => handle
            .join()
            .map_err(|_| CommandError::WaitFailed)?
            .map_err(|_| CommandError::WaitFailed)?,
        None => Vec::new(),
    };

    Ok(Output {
        status,
        stdout,
        stderr: Vec::new(),
    })
}

pub fn snapshot() -> Snapshot {
    Snapshot {
        generated_at: Local::now().to_rfc3339_opts(SecondsFormat::Secs, false),
        harnesses: vec![dsh(), opencode(), agy(), t3()],
        systemd: systemd_status(),
        repos: repos(),
        memory_mcp: memory_mcp(),
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
}

fn dsh() -> Harness {
    let dir = home().join(".dsh/sessions");
    dir_harness(
        "dsh",
        Some("dsh-web-agentrouter.service"),
        Some(("dsh", &["--version"])),
        &dir,
        &has_extension("zstd"),
    )
}

fn opencode() -> Harness {
    let db = home().join(".local/share/opencode/opencode.db");
    file_harness(
        "opencode",
        Some("opencode.service"),
        Some(("opencode", &["--version"])),
        &db,
    )
}

fn agy() -> Harness {
    let home = home();
    let dir = home.join(".gemini/antigravity-cli/conversations");
    let bin = resolve_program(&home, "agy");
    let bin_str = bin.to_string_lossy().into_owned();
    dir_harness(
        "agy",
        Some("antigravity-cli-daemon-reload.timer"),
        Some((&bin_str, &["--version"])),
        &dir,
        &has_extension("pb"),
    )
}

fn t3() -> Harness {
    let dir = home().join(".t3/userdata/logs");
    dir_harness(
        "t3",
        None,
        Some(("t3", &["--version"])),
        &dir,
        &has_extension("ndjson"),
    )
}

fn is_executable_file(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path)
            .map(|meta| meta.is_file() && (meta.permissions().mode() & 0o111 != 0))
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

fn resolve_program(home: &Path, name: &str) -> PathBuf {
    if home.as_os_str().is_empty() {
        return PathBuf::from(name);
    }
    let local_bin = home.join(".local/bin").join(name);
    if is_executable_file(&local_bin) {
        local_bin
    } else {
        PathBuf::from(name)
    }
}

fn has_extension(extension: &str) -> impl Fn(&Path) -> bool {
    let extension = extension.to_ascii_lowercase();
    move |path: &Path| {
        path.extension()
            .map(|value| value.to_string_lossy().to_ascii_lowercase() == extension)
            .unwrap_or(false)
    }
}

fn dir_harness(
    name: &str,
    unit: Option<&str>,
    version_cmd: Option<(&str, &[&str])>,
    dir: &Path,
    matcher: &dyn Fn(&Path) -> bool,
) -> Harness {
    let mut files = 0;
    let mut bytes = 0;
    let mut latest: Option<SystemTime> = None;
    if dir.is_dir() && !filter::is_sensitive_path(dir) {
        walk_stats(dir, matcher, 0, &mut files, &mut bytes, &mut latest);
    }
    Harness {
        name: name.to_string(),
        unit_active: unit.and_then(unit_active),
        version: version_cmd.and_then(|(program, args)| version(program, args)),
        data_files: files,
        data_bytes: bytes,
        latest_mtime: latest.map(mtime_rfc3339),
    }
}

fn file_harness(
    name: &str,
    unit: Option<&str>,
    version_cmd: Option<(&str, &[&str])>,
    file: &Path,
) -> Harness {
    let mut harness = Harness {
        name: name.to_string(),
        unit_active: unit.and_then(unit_active),
        version: version_cmd.and_then(|(program, args)| version(program, args)),
        data_files: 0,
        data_bytes: 0,
        latest_mtime: None,
    };
    if file.is_file() && !filter::is_sensitive_path(file) {
        if let Ok(metadata) = fs::metadata(file) {
            harness.data_files = 1;
            harness.data_bytes = metadata.len();
            harness.latest_mtime = metadata.modified().ok().map(mtime_rfc3339);
        }
    }
    harness
}

fn walk_stats(
    dir: &Path,
    matcher: &dyn Fn(&Path) -> bool,
    depth: usize,
    files: &mut u64,
    bytes: &mut u64,
    latest: &mut Option<SystemTime>,
) {
    if depth > MAX_WALK_DEPTH || *files >= MAX_WALK_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if *files >= MAX_WALK_FILES {
            return;
        }
        let path = entry.path();
        if filter::is_sensitive_path(&path) {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            walk_stats(&path, matcher, depth + 1, files, bytes, latest);
        } else if file_type.is_file() && matcher(&path) {
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            *files += 1;
            *bytes += metadata.len();
            if let Ok(modified) = metadata.modified() {
                if latest.is_none_or(|current| modified > current) {
                    *latest = Some(modified);
                }
            }
        }
    }
}

fn mtime_rfc3339(time: SystemTime) -> String {
    let local: DateTime<Local> = time.into();
    local.to_rfc3339_opts(SecondsFormat::Secs, false)
}

fn unit_active(unit: &str) -> Option<String> {
    let mut cmd = Command::new("systemctl");
    cmd.args(["--user", "is-active", unit]);
    let output = run_command_output(&mut cmd)?;
    let state = String::from_utf8_lossy(&output.stdout).trim().to_string();
    match state.as_str() {
        "active" | "inactive" | "failed" | "activating" | "deactivating" => Some(state),
        _ => None,
    }
}

fn version(program: &str, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    let output = run_command_output(&mut cmd)?;
    if !output.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()?
        .trim()
        .to_string();
    if line.is_empty() || line.chars().count() > 80 || filter::contains_sensitive_text(&line) {
        return None;
    }
    Some(line)
}

fn systemd_status() -> Systemd {
    let mut failed_cmd = Command::new("systemctl");
    failed_cmd.args([
        "--user",
        "list-units",
        "--state=failed",
        "--no-legend",
        "--no-pager",
    ]);
    let failed_units = run_command_output(&mut failed_cmd)
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(parse_failed_unit)
                .collect()
        })
        .unwrap_or_default();
    let mut timers_cmd = Command::new("systemctl");
    timers_cmd.args(["--user", "list-timers", "--no-legend", "--no-pager"]);
    let active_timers = run_command_output(&mut timers_cmd)
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter(|line| line.contains(".timer"))
                .count() as u64
        })
        .unwrap_or(0);
    Systemd {
        failed_units,
        active_timers,
    }
}

fn parse_failed_unit(line: &str) -> Option<String> {
    let cleaned = line.trim().trim_start_matches(|character: char| {
        character == '●' || character == '*' || character.is_whitespace()
    });
    let unit = cleaned.split_whitespace().next()?;
    if unit.ends_with(".service")
        || unit.ends_with(".timer")
        || unit.ends_with(".socket")
        || unit.ends_with(".scope")
    {
        Some(unit.to_string())
    } else {
        None
    }
}

fn repos() -> Vec<Repo> {
    let home = home();
    let specs = [
        ("policy-discussion", home.join("work/public-notes")),
        ("agents", home.join(".agents")),
        ("opencode-config", home.join(".config/opencode")),
        ("muse-hub", home.join("muse-hub")),
        ("antigravity-config", home.join("antigravity-config")),
        ("antigravity-history", home.join("antigravity-history")),
    ];
    specs
        .into_iter()
        .filter_map(|(name, path)| repo_status(name, &path))
        .collect()
}

fn repo_status(name: &str, path: &Path) -> Option<Repo> {
    if !path.join(".git").exists() || filter::is_sensitive_path(path) {
        return None;
    }
    let branch = git(path, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let head = git(path, &["rev-parse", "--short", "HEAD"]).unwrap_or_default();
    let dirty = git(path, &["status", "--porcelain"])
        .map(|text| text.lines().filter(|line| !line.trim().is_empty()).count() as u64)
        .unwrap_or(0);
    let (ahead, behind) = git(
        path,
        &["rev-list", "--left-right", "--count", "@{u}...HEAD"],
    )
    .map(|text| parse_counts(&text))
    .unwrap_or((0, 0));
    Some(Repo {
        name: name.to_string(),
        branch,
        dirty,
        ahead,
        behind,
        head,
    })
}

fn git(path: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(path).args(args);
    let output = run_command_output(&mut cmd)?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// `git rev-list --left-right --count @{u}...HEAD` の "behind\tahead" を解釈する。
pub(crate) fn parse_counts(raw: &str) -> (u64, u64) {
    let mut parts = raw.split_whitespace();
    let behind = parts
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let ahead = parts
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    (ahead, behind)
}

/// Memory MCP の最終更新日時を Tier 1 の鮮度指標として読む。
/// 認証トークンは fnox (age) から取得（未設定時のみ ~/.dsh/.env へフォールバック）し、argv には出さない（curl 設定は stdin）。
fn memory_mcp() -> MemoryMcp {
    let checked_at = Local::now().to_rfc3339_opts(SecondsFormat::Secs, false);
    let mut status = MemoryMcp {
        reachable: false,
        entities: 0,
        relations: 0,
        last_updated: None,
        checked_at,
    };
    let Some(url) = memory_mcp_url() else {
        eprintln!("hub-collect: memory_mcp skipped (reason=missing_url)");
        return status;
    };
    let Some(token) = memory_token() else {
        eprintln!("hub-collect: memory_mcp skipped (reason=missing_token)");
        return status;
    };
    let body = match fetch_memory_graph(&url, &token) {
        Ok(body) => body,
        Err(reason) => {
            eprintln!("hub-collect: memory_mcp failed (reason={reason})");
            return status;
        }
    };
    if let Some((entities, relations, last_updated)) = parse_memory_graph(&body) {
        status.reachable = true;
        status.entities = entities;
        status.relations = relations;
        status.last_updated = last_updated;
    } else {
        eprintln!("hub-collect: memory_mcp failed (reason=invalid_payload)");
    }
    status
}

fn memory_mcp_url() -> Option<String> {
    if let Ok(raw) = std::env::var("MEMORY_MCP_URL") {
        if let Some(url) = normalize_non_empty(&raw) {
            return checked_memory_mcp_url(url);
        }
    }
    fnox_get("MEMORY_MCP_URL").and_then(checked_memory_mcp_url)
}

fn checked_memory_mcp_url(url: String) -> Option<String> {
    if is_allowed_memory_mcp_url(&url) {
        return Some(url);
    }
    eprintln!("hub-collect: memory_mcp skipped (reason=url_not_allowed)");
    None
}

/// Bearer トークンを送ってよい URL は https、または loopback への http のみ。
fn is_allowed_memory_mcp_url(url: &str) -> bool {
    let url = url.to_ascii_lowercase();
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let host = if let Some(stripped) = authority.strip_prefix('[') {
        match stripped.find(']') {
            Some(end) => &authority[..end + 2],
            None => return false,
        }
    } else {
        authority.split(':').next().unwrap_or("")
    };
    matches!(host, "127.0.0.1" | "localhost" | "[::1]")
}

fn memory_token() -> Option<String> {
    if let Some(token) = fnox_get("MEMORY_TOKEN") {
        return Some(token);
    }
    env_file_memory_token(&home().join(".dsh/.env"))
}

fn fnox_get(key: &str) -> Option<String> {
    let shim = home().join(".local/share/mise/shims/fnox");
    let candidates: [&Path; 2] = [shim.as_path(), Path::new("fnox")];
    for bin in candidates {
        let mut cmd = Command::new(bin);
        cmd.args(["get", key]);
        let Some(output) = run_command_output(&mut cmd) else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        if let Some(value) = parse_fnox_stdout(&output.stdout) {
            return Some(value);
        }
    }
    None
}

fn normalize_non_empty(raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn parse_fnox_stdout(stdout: &[u8]) -> Option<String> {
    normalize_non_empty(&String::from_utf8_lossy(stdout))
}

fn env_file_memory_token(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    parse_env_token(&text)
}

fn strip_matching_quotes(value: &str) -> &str {
    if value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')))
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

fn parse_env_token(text: &str) -> Option<String> {
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("MEMORY_TOKEN=") {
            let value = strip_matching_quotes(value.trim()).trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn build_curl_config(url: &str, token: &str, body: &str) -> Result<String, &'static str> {
    if url.trim().is_empty() || url.contains(['\r', '\n']) {
        return Err("invalid_url");
    }
    if token.trim().is_empty() || token.contains(['\r', '\n']) {
        return Err("invalid_token");
    }
    let escaped_url = escape_curl_config(url);
    let escaped_token = escape_curl_config(token);
    let escaped_body = escape_curl_config(body);
    Ok(format!(
        "url = \"{escaped_url}\"\nheader = \"Authorization: Bearer {escaped_token}\"\nheader = \"Content-Type: application/json\"\nheader = \"Accept: application/json, text/event-stream\"\ndata = \"{escaped_body}\"\nsilent\nshow-error\nmax-time = 10\n"
    ))
}

fn fetch_memory_graph(url: &str, token: &str) -> Result<String, &'static str> {
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"read_graph","arguments":{}}}"#;
    let config = build_curl_config(url, token, body)?;
    let mut child = Command::new("curl")
        .args(["--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "curl_spawn_failed")?;
    let Some(mut stdin) = child.stdin.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("curl_stdin_unavailable");
    };
    if stdin.write_all(config.as_bytes()).is_err() {
        drop(stdin);
        let _ = child.kill();
        let _ = child.wait();
        return Err("curl_stdin_write_failed");
    }
    drop(stdin);
    let output = wait_child_with_timeout(child, CURL_COMMAND_TIMEOUT).map_err(|err| match err {
        CommandError::TimedOut => "curl_timed_out",
        CommandError::SpawnFailed | CommandError::WaitFailed => "curl_wait_failed",
    })?;
    if !output.status.success() {
        return Err("curl_exit_nonzero");
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn escape_curl_config(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// JSON-RPC 応答（必要なら SSE）から graph の件数と last_updated を取り出す。
pub(crate) fn parse_memory_graph(raw: &str) -> Option<(u64, u64, Option<String>)> {
    let text = if raw.trim_start().starts_with("data:") {
        raw.lines()
            .filter_map(|line| line.strip_prefix("data: "))
            .next_back()?
            .trim()
    } else {
        raw.trim()
    };
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let graph_text = value
        .get("result")?
        .get("content")?
        .as_array()?
        .first()?
        .get("text")?
        .as_str()?;
    let graph: serde_json::Value = serde_json::from_str(graph_text).ok()?;
    let entities = graph.get("entities")?.as_array()?;
    let relations = graph
        .get("relations")
        .and_then(|value| value.as_array())
        .map(|value| value.len())
        .unwrap_or(0) as u64;
    let mut last_updated = None;
    for entity in entities {
        if entity.get("name").and_then(|value| value.as_str()) == Some("memory-mcp-meta") {
            if let Some(observations) = entity
                .get("observations")
                .and_then(|value| value.as_array())
            {
                for observation in observations {
                    if let Some(rest) = observation
                        .as_str()
                        .and_then(|value| value.strip_prefix("last_updated: "))
                    {
                        last_updated = Some(rest.to_string());
                    }
                }
            }
        }
    }
    Some((entities.len() as u64, relations, last_updated))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let seq = TEMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("{prefix}-{}-{seq}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn parses_ahead_behind() {
        assert_eq!(parse_counts("3\t7"), (7, 3));
        assert_eq!(parse_counts("0\t0"), (0, 0));
        assert_eq!(parse_counts("bad"), (0, 0));
    }

    #[test]
    fn parses_failed_units() {
        assert_eq!(
            parse_failed_unit("● foo.service loaded failed failed Foo"),
            Some("foo.service".to_string())
        );
        assert_eq!(parse_failed_unit(""), None);
    }

    #[test]
    fn parses_memory_graph_payload() {
        let raw = r#"{"result":{"content":[{"type":"text","text":"{\"entities\":[{\"name\":\"memory-mcp-meta\",\"observations\":[\"last_updated: 2026-12-12T12:24:45+09:00\"]}],\"relations\":[]}"}]}}"#;
        assert_eq!(
            parse_memory_graph(raw),
            Some((1, 0, Some("2026-12-12T12:24:45+09:00".to_string())))
        );
    }

    #[test]
    fn memory_mcp_url_allows_only_https_or_loopback_http() {
        assert!(is_allowed_memory_mcp_url("https://memory.example.com/mcp"));
        assert!(is_allowed_memory_mcp_url("http://127.0.0.1:8911/mcp"));
        assert!(is_allowed_memory_mcp_url("http://localhost:8911/mcp"));
        assert!(is_allowed_memory_mcp_url("http://[::1]:8911/mcp"));
        assert!(!is_allowed_memory_mcp_url("http://memory.example.com/mcp"));
        assert!(!is_allowed_memory_mcp_url(
            "http://127.0.0.1.evil.example/mcp"
        ));
        assert!(!is_allowed_memory_mcp_url(
            "http://127.0.0.1:8911@evil.example/mcp"
        ));
        assert!(!is_allowed_memory_mcp_url("ftp://127.0.0.1/mcp"));
    }

    #[test]
    fn rejects_invalid_memory_payload() {
        assert_eq!(parse_memory_graph("{}"), None);
        assert_eq!(parse_memory_graph("not json"), None);
    }

    #[test]
    fn parses_fnox_and_env_token_outputs() {
        assert_eq!(parse_fnox_stdout(b"tok_123\n"), Some("tok_123".to_string()));
        assert_eq!(parse_fnox_stdout(b"   \n"), None);
        assert_eq!(
            parse_env_token("OTHER=1\nMEMORY_TOKEN=abc\n"),
            Some("abc".to_string())
        );
        assert_eq!(
            parse_env_token("MEMORY_TOKEN=\"quoted_abc\"\n"),
            Some("quoted_abc".to_string())
        );
        assert_eq!(
            parse_env_token("MEMORY_TOKEN='single_abc'\n"),
            Some("single_abc".to_string())
        );
        assert_eq!(parse_env_token("MEMORY_TOKEN=\"\"\n"), None);
        assert_eq!(parse_env_token("MEMORY_TOKEN=   \n"), None);
    }

    #[test]
    fn curl_config_rejects_newlines_and_escapes_token() {
        assert_eq!(
            build_curl_config("https://example.invalid/mcp", "tok\nheader = \"x\"", "{}"),
            Err("invalid_token")
        );
        assert_eq!(
            build_curl_config("https://example.invalid/mcp", "tok\r\ninject", "{}"),
            Err("invalid_token")
        );
        assert_eq!(
            build_curl_config("https://example.invalid/mcp\nurl=evil", "tok", "{}"),
            Err("invalid_url")
        );
        let config =
            build_curl_config("https://example.invalid/mcp", "tok\"\\123", "{}").expect("config");
        assert!(config.contains("header = \"Authorization: Bearer tok\\\"\\\\123\""));
    }

    #[test]
    fn rfc3339_uses_explicit_offset_instead_of_z() {
        let ts = mtime_rfc3339(SystemTime::UNIX_EPOCH);
        assert!(!ts.ends_with('Z'));
        assert!(ts.contains('+') || ts.rsplit('T').next().is_some_and(|t| t.contains('-')));
    }

    #[test]
    fn collects_agy_pb_files_only_and_skips_sensitive_subdirs() {
        let dir = TempDir::new("hub-agy-test");
        fs::create_dir_all(dir.path.join("secrets")).expect("create secrets");
        fs::create_dir_all(dir.path.join("nested/tier2")).expect("create nested tier2");
        fs::write(dir.path.join("conv-1.pb"), b"12345").expect("write pb 1");
        fs::write(dir.path.join("conv-2.pb"), b"6789012").expect("write pb 2");
        fs::write(dir.path.join("notes.txt"), b"ignored").expect("write txt");
        fs::write(dir.path.join("secrets/hidden.pb"), b"999999").expect("write sensitive pb");
        fs::write(dir.path.join("nested/tier2/hidden.pb"), b"888888").expect("write tier2 pb");

        let harness = dir_harness("agy", None, None, &dir.path, &has_extension("pb"));
        assert_eq!(harness.name, "agy");
        assert_eq!(harness.data_files, 2);
        assert_eq!(harness.data_bytes, 12);
        assert!(harness.latest_mtime.is_some());
    }

    #[test]
    fn resolves_local_bin_program_when_present() {
        let fake_home = TempDir::new("hub-home-test");
        assert_eq!(
            resolve_program(&fake_home.path, "agy"),
            PathBuf::from("agy")
        );

        let bin_dir = fake_home.path.join(".local/bin");
        fs::create_dir_all(&bin_dir).expect("create local bin");
        let agy_bin = bin_dir.join("agy");
        fs::write(&agy_bin, b"#!/bin/sh\n").expect("write fake bin");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&agy_bin, fs::Permissions::from_mode(0o644))
                .expect("set non-exec perms");
            assert_eq!(
                resolve_program(&fake_home.path, "agy"),
                PathBuf::from("agy")
            );
            fs::set_permissions(&agy_bin, fs::Permissions::from_mode(0o755))
                .expect("set exec perms");
        }
        assert_eq!(resolve_program(&fake_home.path, "agy"), agy_bin);
        assert_eq!(resolve_program(Path::new(""), "agy"), PathBuf::from("agy"));
    }

    #[test]
    fn version_requires_zero_exit_status_even_with_stdout() {
        assert_eq!(
            version("sh", &["-c", "printf 'fake 1.0.0\\n'; exit 1"]),
            None
        );
        assert_eq!(
            version("sh", &["-c", "printf 'ok 1.0.0\\n'; exit 0"]),
            Some("ok 1.0.0".to_string())
        );
    }

    #[test]
    fn command_with_timeout_returns_stdout_within_deadline() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "printf 'hello\\n'"]);
        let output =
            run_command_with_timeout(&mut cmd, Duration::from_secs(2)).expect("command succeeds");
        assert!(output.status.success());
        assert_eq!(output.stdout, b"hello\n");
    }

    #[test]
    fn command_with_timeout_kills_slow_process() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "exec sleep 10"]);
        let started = Instant::now();
        let err = run_command_with_timeout(&mut cmd, Duration::from_millis(100))
            .expect_err("command should time out");
        assert_eq!(err, CommandError::TimedOut);
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "timed out command waited too long: {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn command_with_timeout_drains_large_stdout_without_deadlock() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "head -c 131072 /dev/zero"]);
        let output =
            run_command_with_timeout(&mut cmd, Duration::from_secs(5)).expect("large output");
        assert!(output.status.success());
        assert_eq!(output.stdout.len(), 131_072);
    }

    #[test]
    fn command_with_timeout_reports_spawn_failure() {
        let mut cmd = Command::new("/nonexistent-command-for-hub-collect-test");
        let err = run_command_with_timeout(&mut cmd, Duration::from_secs(1))
            .expect_err("missing binary should fail to spawn");
        assert_eq!(err, CommandError::SpawnFailed);
    }
}
