use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::Path;

const MAX_CONTEXT_BYTES: usize = 1024 * 1024;

use crate::arch::{self, ArchSnapshot};
use crate::filter;
use crate::model::Snapshot;

pub fn write_all(hub: &Path, snapshot: &Snapshot) -> Result<(), String> {
    if filter::is_sensitive_path(hub) {
        return Err("hub path is sensitive".to_string());
    }
    ensure_not_symlink(hub, "hub path")?;
    let state_dir = hub.join("state");
    let ledger_dir = hub.join("ledger");
    let memory_dir = hub.join("memory");
    ensure_not_symlink(&state_dir, "state dir")?;
    ensure_not_symlink(&ledger_dir, "ledger dir")?;
    ensure_not_symlink(&memory_dir, "memory dir")?;
    fs::create_dir_all(&state_dir).map_err(|error| format!("create state dir: {error}"))?;
    fs::create_dir_all(&ledger_dir).map_err(|error| format!("create ledger dir: {error}"))?;
    fs::create_dir_all(&memory_dir).map_err(|error| format!("create memory dir: {error}"))?;

    // Generate and guard every artifact before writing any of them, so a
    // validation failure cannot leave state/current.json ahead of the
    // architecture and ledger outputs.
    let json = serde_json::to_string_pretty(snapshot)
        .map_err(|error| format!("serialize state: {error}"))?;
    guard("state/current.json", &json)?;

    let context_path = state_dir.join("context.md");
    let existing_context = read_existing_context(&context_path)?;
    let context = render_context(snapshot, existing_context.as_deref());
    guard("state/context.md", &context)?;

    let architecture = arch::generate_all(&ArchSnapshot::from(snapshot))?;

    let (ledger_path, ledger_line) = ledger_entry(snapshot)?;
    guard(&ledger_path, &ledger_line)?;

    arch::atomic_write(&state_dir.join("current.json"), &format!("{json}\n"))
        .map_err(|error| format!("write state: {error}"))?;
    arch::atomic_write(&context_path, &context)
        .map_err(|error| format!("write context: {error}"))?;
    arch::write_generated(&hub.join("architecture"), &architecture)
        .map_err(|error| format!("write architecture: {error}"))?;
    append_ledger_line(hub, &ledger_path, &ledger_line)
}

fn ensure_not_symlink(path: &Path, label: &str) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(format!("refusing symlink for {label}")),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("inspect {label}: {error}")),
    }
}

fn read_existing_context(path: &Path) -> Result<Option<String>, String> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("inspect context: {error}")),
    };
    if meta.file_type().is_symlink() {
        return Err("refusing symlink for context.md".to_string());
    }
    if !meta.is_file() {
        return Err("refusing non-regular context.md".to_string());
    }
    if meta.len() > MAX_CONTEXT_BYTES as u64 {
        return Err("context.md exceeds size limit".to_string());
    }
    let file = fs::File::open(path).map_err(|error| format!("open context: {error}"))?;
    let mut buf = Vec::new();
    file.take((MAX_CONTEXT_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|error| format!("read context: {error}"))?;
    if buf.len() > MAX_CONTEXT_BYTES {
        return Err("context.md exceeds size limit".to_string());
    }
    String::from_utf8(buf)
        .map(Some)
        .map_err(|error| format!("decode context utf-8: {error}"))
}

fn guard(name: &str, text: &str) -> Result<(), String> {
    if filter::contains_sensitive_text(text) {
        Err(format!("refusing to write sensitive text in {name}"))
    } else {
        Ok(())
    }
}

fn extract_manual_memo(existing: Option<&str>) -> String {
    let Some(text) = existing else {
        return "-".to_string();
    };
    let mut lines = text.lines();
    let found = lines.any(|line| line.trim_end() == "## 手動メモ");
    if !found {
        return "-".to_string();
    }
    let rest: Vec<&str> = lines.collect();
    let memo = rest.join("\n").trim().to_string();
    if memo.is_empty() {
        "-".to_string()
    } else {
        memo
    }
}

pub(crate) fn render_context(snapshot: &Snapshot, existing_context: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str("# Agent Hub Context\n\n");
    out.push_str(&format!("- 生成: {}\n", snapshot.generated_at));
    out.push_str(&format!(
        "- failed units: {}\n",
        snapshot.systemd.failed_units.len()
    ));
    out.push_str(&format!(
        "- active timers: {}\n\n",
        snapshot.systemd.active_timers
    ));

    out.push_str("## ハーネス\n\n");
    out.push_str("| ハーネス | unit | version | files | bytes | latest |\n");
    out.push_str("| --- | --- | --- | --- | --- | --- |\n");
    for harness in &snapshot.harnesses {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            harness.name,
            harness.unit_active.as_deref().unwrap_or("-"),
            harness.version.as_deref().unwrap_or("-"),
            harness.data_files,
            harness.data_bytes,
            harness.latest_mtime.as_deref().unwrap_or("-"),
        ));
    }

    out.push_str("\n## systemd --user\n\n");
    if snapshot.systemd.failed_units.is_empty() {
        out.push_str("- failed units: なし\n");
    } else {
        out.push_str("- failed units:\n");
        for unit in &snapshot.systemd.failed_units {
            out.push_str(&format!("  - {unit}\n"));
        }
    }

    out.push_str("\n## Memory MCP\n\n");
    if snapshot.memory_mcp.reachable {
        out.push_str(&format!(
            "- entities: {}\n- relations: {}\n- last_updated: {}\n- checked_at: {}\n",
            snapshot.memory_mcp.entities,
            snapshot.memory_mcp.relations,
            snapshot
                .memory_mcp
                .last_updated
                .as_deref()
                .unwrap_or("unknown"),
            snapshot.memory_mcp.checked_at
        ));
    } else {
        out.push_str(&format!(
            "- unreachable\n- checked_at: {}\n",
            snapshot.memory_mcp.checked_at
        ));
    }

    out.push_str("\n## 主要リポジトリ\n\n");
    out.push_str("| リポジトリ | branch | dirty | ahead | behind | head |\n");
    out.push_str("| --- | --- | --- | --- | --- | --- |\n");
    for repo in &snapshot.repos {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            repo.name, repo.branch, repo.dirty, repo.ahead, repo.behind, repo.head,
        ));
    }

    let memo = extract_manual_memo(existing_context);
    out.push_str("\n## 手動メモ\n\n");
    out.push_str(&memo);
    out.push('\n');
    out
}

fn is_valid_year_month(month: &str) -> bool {
    let bytes = month.as_bytes();
    bytes.len() == 7
        && bytes[4] == b'-'
        && bytes[..4].iter().all(|b| b.is_ascii_digit())
        && matches!(&bytes[5..], [b'0', b'1'..=b'9'] | [b'1', b'0'..=b'2'])
}

fn ledger_entry(snapshot: &Snapshot) -> Result<(String, String), String> {
    let month = snapshot
        .generated_at
        .get(0..7)
        .filter(|m| is_valid_year_month(m))
        .ok_or("generated_at is not RFC 3339")?;
    let dsh_state = snapshot
        .harnesses
        .iter()
        .find(|harness| harness.name == "dsh")
        .and_then(|harness| harness.unit_active.as_deref())
        .unwrap_or("-");
    let dirty_total: u64 = snapshot.repos.iter().map(|repo| repo.dirty).sum();
    let summary = format!(
        "dsh={} repos={} dirty={} failed={}",
        dsh_state,
        snapshot.repos.len(),
        dirty_total,
        snapshot.systemd.failed_units.len(),
    );
    let inactive_harnesses: Vec<&str> = snapshot
        .harnesses
        .iter()
        .filter(|harness| harness.unit_active.as_deref() != Some("active"))
        .map(|harness| harness.name.as_str())
        .collect();
    let memory_reachable = snapshot.memory_mcp.reachable;
    let status = if snapshot.systemd.failed_units.is_empty()
        && memory_reachable
        && inactive_harnesses.is_empty()
    {
        "ok"
    } else {
        "warn"
    };
    let entry = serde_json::json!({
        "ts": snapshot.generated_at,
        "harness": "dsh",
        "repo": "<owner>/agent-hub",
        "action": "collect",
        "status": status,
        "summary": summary,
        "ref": "",
        "memory_reachable": memory_reachable,
        "inactive_harnesses": inactive_harnesses,
    });
    let line =
        serde_json::to_string(&entry).map_err(|error| format!("serialize ledger: {error}"))?;
    Ok((format!("ledger/{month}.jsonl"), line))
}

fn append_ledger_line(hub: &Path, relative_path: &str, line: &str) -> Result<(), String> {
    let path = hub.join(relative_path);
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err("refusing symlink for ledger file".to_string());
        }
        Ok(meta) if !meta.is_file() => {
            return Err("refusing non-regular ledger file".to_string());
        }
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(format!("inspect ledger: {error}")),
    }
    let mut opts = OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts
        .open(&path)
        .map_err(|error| format!("open ledger: {error}"))?;
    writeln!(file, "{line}").map_err(|error| format!("append ledger: {error}"))?;
    file.sync_all()
        .map_err(|error| format!("sync ledger: {error}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Harness, Repo, Snapshot, Systemd};

    fn sample() -> Snapshot {
        Snapshot {
            generated_at: "2026-12-12T10:00:00+09:00".to_string(),
            harnesses: vec![Harness {
                name: "dsh".to_string(),
                unit_active: Some("active".to_string()),
                version: Some("dsh 0.0.0".to_string()),
                data_files: 1,
                data_bytes: 2,
                latest_mtime: None,
            }],
            systemd: Systemd {
                failed_units: Vec::new(),
                active_timers: 3,
            },
            memory_mcp: crate::model::MemoryMcp {
                reachable: true,
                entities: 1,
                relations: 0,
                last_updated: Some("2026-12-12T12:00:00+09:00".to_string()),
                checked_at: "2026-12-12T12:00:00+09:00".to_string(),
            },
            repos: vec![Repo {
                name: "agents".to_string(),
                branch: "master".to_string(),
                dirty: 0,
                ahead: 0,
                behind: 0,
                head: "abc1234".to_string(),
            }],
        }
    }

    #[test]
    fn context_has_no_absolute_home() {
        let context = render_context(&sample(), None);
        assert!(!context.contains("/home/"));
        assert!(context.contains("dsh"));
        assert!(context.ends_with("## 手動メモ\n\n-\n"));
    }

    #[test]
    fn render_context_preserves_manual_memo_and_defaults_when_empty() {
        let existing = "# Old\n\n## 手動メモ\n\n- keep line 1\n- keep line 2\n\n";
        let rendered = render_context(&sample(), Some(existing));
        assert!(rendered.ends_with("## 手動メモ\n\n- keep line 1\n- keep line 2\n"));

        let empty_memo = "# Old\n\n## 手動メモ\n\n   \n";
        let rendered_empty = render_context(&sample(), Some(empty_memo));
        assert!(rendered_empty.ends_with("## 手動メモ\n\n-\n"));

        let no_section = "# Old\n\nno memo section\n";
        let rendered_missing = render_context(&sample(), Some(no_section));
        assert!(rendered_missing.ends_with("## 手動メモ\n\n-\n"));
    }

    #[test]
    fn write_all_preserves_manual_memo_and_guards_sensitive_content() {
        let dir = std::env::temp_dir().join(format!("hub-memo-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("state")).expect("create state");
        let context_path = dir.join("state/context.md");
        fs::write(
            &context_path,
            "# Agent Hub Context\n\n## 手動メモ\n\n- note A\n",
        )
        .expect("seed context");

        write_all(&dir, &sample()).expect("write_all preserves safe memo");
        let updated = fs::read_to_string(&context_path).expect("read updated");
        assert!(updated.ends_with("## 手動メモ\n\n- note A\n"));

        fs::write(
            &context_path,
            "# Agent Hub Context\n\n## 手動メモ\n\nAuthorization: Bearer secret\n",
        )
        .expect("seed sensitive memo");
        assert!(write_all(&dir, &sample()).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_all_does_not_update_state_when_guarded_artifact_fails() {
        let dir = std::env::temp_dir().join(format!("hub-atomic-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("state")).expect("create state");
        write_all(&dir, &sample()).expect("initial write_all");

        let state_path = dir.join("state/current.json");
        let ledger_path = dir.join("ledger/2026-12.jsonl");
        fs::write(&state_path, "sentinel state\n").expect("seed state sentinel");
        let ledger_before = fs::read_to_string(&ledger_path).expect("read ledger");

        fs::write(
            dir.join("state/context.md"),
            "# Agent Hub Context\n\n## 手動メモ\n\nAuthorization: Bearer secret\n",
        )
        .expect("seed sensitive memo");

        let error = write_all(&dir, &sample()).expect_err("sensitive memo must fail");
        assert!(
            error.contains("state/context.md"),
            "names artifact: {error}"
        );
        assert_eq!(
            fs::read_to_string(&state_path).expect("read state"),
            "sentinel state\n"
        );
        assert_eq!(
            fs::read_to_string(&ledger_path).expect("read ledger"),
            ledger_before
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn writes_jsonl_ledger_line_and_architecture() {
        let dir = std::env::temp_dir().join(format!("hub-collect-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let snap = sample();
        write_all(&dir, &snap).expect("write_all");
        let text = fs::read_to_string(dir.join("ledger/2026-12.jsonl")).expect("ledger");
        let last = text.lines().last().expect("line");
        let value: serde_json::Value = serde_json::from_str(last).expect("json");
        assert_eq!(value["harness"], "dsh");
        assert_eq!(value["action"], "collect");
        assert!(dir.join("architecture/tier1-architecture.json").is_file());
        assert!(dir.join("architecture/tier1-hub.d2").is_file());
        assert!(dir.join("architecture/index.html").is_file());
        let arch_snap = ArchSnapshot::from(&snap);
        arch::check_architecture(&dir.join("architecture"), &arch_snap).expect("arch up to date");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ledger_status_warns_when_memory_unreachable_or_harness_inactive() {
        let dir =
            std::env::temp_dir().join(format!("hub-collect-test-ledger-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut snap = sample();
        snap.memory_mcp.reachable = false;
        snap.harnesses.push(Harness {
            name: "t3".to_string(),
            unit_active: Some("inactive".to_string()),
            version: None,
            data_files: 0,
            data_bytes: 0,
            latest_mtime: None,
        });
        write_all(&dir, &snap).expect("write_all");
        let text = fs::read_to_string(dir.join("ledger/2026-12.jsonl")).expect("ledger");
        let last = text.lines().last().expect("line");
        let value: serde_json::Value = serde_json::from_str(last).expect("json");
        assert_eq!(value["status"], "warn");
        assert_eq!(value["memory_reachable"], false);
        assert_eq!(value["inactive_harnesses"][0], "t3");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn guard_rejects_sensitive_text() {
        let error = guard("state/context.md", "Authorization: Bearer x").expect_err("sensitive");
        assert!(
            error.contains("state/context.md"),
            "names artifact: {error}"
        );
        assert!(guard("state/context.md", "dsh=active").is_ok());
    }

    #[test]
    fn append_ledger_rejects_malformed_generated_at() {
        let mut snap = sample();
        snap.generated_at = "../../x".to_string();
        assert!(ledger_entry(&snap).is_err());
        snap.generated_at = "2026-00-01T00:00:00+09:00".to_string();
        assert!(ledger_entry(&snap).is_err());
        snap.generated_at = "2026-13-01T00:00:00+09:00".to_string();
        assert!(ledger_entry(&snap).is_err());
    }

    #[test]
    fn read_existing_context_rejects_oversized_file() {
        let dir = std::env::temp_dir().join(format!("hub-big-ctx-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create dir");
        let path = dir.join("context.md");
        fs::write(&path, "a".repeat(MAX_CONTEXT_BYTES + 1)).expect("write oversized");
        assert!(read_existing_context(&path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn write_all_and_append_ledger_reject_symlinks() {
        use std::os::unix::fs::symlink;

        let dir = std::env::temp_dir().join(format!("hub-symlink-write-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("state")).expect("create state");
        fs::create_dir_all(dir.join("ledger")).expect("create ledger");
        let target = dir.join("target.txt");
        fs::write(&target, "original\n").expect("write target");

        let ledger_link = dir.join("ledger/2026-12.jsonl");
        symlink(&target, &ledger_link).expect("symlink ledger");
        let (ledger_path, ledger_line) = ledger_entry(&sample()).expect("ledger entry");
        assert!(append_ledger_line(&dir, &ledger_path, &ledger_line).is_err());
        assert_eq!(
            fs::read_to_string(&target).expect("read target"),
            "original\n"
        );

        let ctx_link = dir.join("state/context.md");
        symlink(&target, &ctx_link).expect("symlink context");
        assert!(read_existing_context(&ctx_link).is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
