use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use crate::arch::{self, ArchSnapshot};
use crate::filter;
use crate::model::Snapshot;

pub fn write_all(hub: &Path, snapshot: &Snapshot) -> Result<(), String> {
    if filter::is_sensitive_path(hub) {
        return Err("hub path is sensitive".to_string());
    }
    let state_dir = hub.join("state");
    fs::create_dir_all(&state_dir).map_err(|error| format!("create state dir: {error}"))?;
    fs::create_dir_all(hub.join("ledger"))
        .map_err(|error| format!("create ledger dir: {error}"))?;
    fs::create_dir_all(hub.join("memory"))
        .map_err(|error| format!("create memory dir: {error}"))?;

    let json = serde_json::to_string_pretty(snapshot)
        .map_err(|error| format!("serialize state: {error}"))?;
    guard(&json)?;
    arch::atomic_write(&state_dir.join("current.json"), &format!("{json}\n"))
        .map_err(|error| format!("write state: {error}"))?;

    let context_path = state_dir.join("context.md");
    let existing_context = fs::read_to_string(&context_path).ok();
    let context = render_context(snapshot, existing_context.as_deref());
    guard(&context)?;
    arch::atomic_write(&context_path, &context)
        .map_err(|error| format!("write context: {error}"))?;

    let arch_snapshot = ArchSnapshot::from(snapshot);
    arch::write_architecture(&hub.join("architecture"), &arch_snapshot)
        .map_err(|error| format!("write architecture: {error}"))?;

    append_ledger(hub, snapshot)
}

fn guard(text: &str) -> Result<(), String> {
    if filter::contains_sensitive_text(text) {
        Err("refusing to write sensitive text".to_string())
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

fn append_ledger(hub: &Path, snapshot: &Snapshot) -> Result<(), String> {
    let month = snapshot
        .generated_at
        .get(0..7)
        .ok_or("generated_at is not RFC 3339")?;
    let month_bytes = month.as_bytes();
    let month_num: u32 = month.get(5..7).and_then(|m| m.parse().ok()).unwrap_or(0);
    if !(month_bytes[0..4].iter().all(|b| b.is_ascii_digit())
        && month_bytes[4] == b'-'
        && (1..=12).contains(&month_num))
    {
        return Err("generated_at is not RFC 3339".to_string());
    }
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
    guard(&line)?;
    let path = hub.join("ledger").join(format!("{month}.jsonl"));
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| format!("open ledger: {error}"))?;
    writeln!(file, "{line}").map_err(|error| format!("append ledger: {error}"))?;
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
    fn ledger_status_warns_when_memory_unreachable_or_harness_inactive() {
        let dir = std::env::temp_dir().join(format!("hub-ledger-test-{}", std::process::id()));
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
    fn append_ledger_rejects_traversal_generated_at() {
        let dir =
            std::env::temp_dir().join(format!("hub-ledger-traversal-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create dir");
        let mut snap = sample();
        snap.generated_at = "../../evil".to_string();
        assert!(append_ledger(&dir, &snap).is_err());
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
    fn guard_rejects_sensitive_text() {
        assert!(guard("Authorization: Bearer x").is_err());
        assert!(guard("dsh=active").is_ok());
    }
}
