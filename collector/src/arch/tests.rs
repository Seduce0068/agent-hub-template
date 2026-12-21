use std::fs;

use super::*;

fn sample_snapshot() -> ArchSnapshot {
    ArchSnapshot {
        generated_at: "2026-12-12T12:27:48+09:00".to_string(),
        harnesses: vec![Harness {
            name: "dsh".to_string(),
            unit_active: Some("active".to_string()),
            version: Some("0.2.3-alpha.3".to_string()),
            data_files: 10,
            data_bytes: 1024,
            latest_mtime: Some("2026-12-12T12:27:48+09:00".to_string()),
        }],
        systemd: Systemd {
            failed_units: Vec::new(),
            active_timers: 35,
        },
        repos: vec![Repo {
            name: "agents".to_string(),
            branch: "master".to_string(),
            dirty: 0,
            ahead: 0,
            behind: 0,
            head: "29007cb".to_string(),
        }],
        memory_mcp: Some(MemoryMcp {
            reachable: true,
            entities: 12,
            relations: 11,
            last_updated: Some("2026-12-12T12:24:45+09:00".to_string()),
            checked_at: "2026-12-12T12:27:50+09:00".to_string(),
        }),
    }
}

#[test]
fn generates_reproducible_outputs() {
    let snap = sample_snapshot();
    let a = generate_all(&snap).expect("generate a");
    let b = generate_all(&snap).expect("generate b");
    assert_eq!(a, b);
    assert!(PC_BRIDGE_TOOLS
        .iter()
        .any(|&(name, cat, _)| name == "pc.dsh_ask" && cat == "dsh"));
    assert!(PUBLIC_HOSTS
        .iter()
        .any(|&(host, cat, _, _, _)| host == "app.example.invalid" && cat == "web"));
    assert!(PUBLIC_HOSTS
        .iter()
        .any(|&(host, cat, _, _, _)| host == "pc-gw.example.invalid" && cat == "mcp"));
    assert!(a["tier1-architecture.json"].contains("\"domainZone\": \"example.invalid\""));
    assert!(a["tier1-architecture.json"].contains("\"app.example.invalid\""));
    assert!(a["tier1-architecture.json"].contains("\"hub.memory_upsert\""));
    assert!(a["tier1-hub.d2"].contains("example.invalid"));
    assert!(a["tier1-hub.d2"].contains("pc-gw.example.invalid"));
    assert!(a["tier1-hub.d2"].contains("memory-mcp.example.invalid"));
    assert!(a["tier1-hub.d2"].contains("Native Pc Bridge MCP / HTTPS Bearer"));
    assert!(a["index.html"].contains("Native Pc Bridge MCP / HTTPS Bearer"));
    assert!(a["index.html"].contains("tab-domains"));
    assert!(a["index.html"].contains("Public Domain Zone: example.invalid"));
    assert!(!a["tier1-hub.d2"].contains("pc-cli (HTTPS Bearer)"));
    assert!(a["tier1-hub.d2"].contains("active_timers: 35 / failed: 0"));
    assert!(a["tier1-hub.d2"].contains("12 entities / 11 relations"));
    assert!(a["tier1-hub.d2"].contains(&format!("ALLOWED_TOOLS: {} tools", PC_BRIDGE_TOOLS.len())));
    assert!(a["index.html"].contains(&format!(
        "pc-bridge Allowed Tools ({})",
        PC_BRIDGE_TOOLS.len()
    )));
    assert!(!a["index.html"].contains(".innerHTML"));
    assert!(a["index.html"].contains("createElementNS"));
    assert!(a["index.html"].contains("minmax(min(100%, 340px), 1fr)"));
    assert!(a["index.html"].contains("viewport-fit=cover"));
}

#[test]
fn handles_missing_memory_mcp_without_fake_zeroes() {
    let raw = r#"{
          "generated_at": "2026-12-12T12:00:00+09:00",
          "harnesses": [],
          "systemd": { "failed_units": ["foo.service", "bar.timer"], "active_timers": 34 },
          "repos": []
        }"#;
    let snap = parse_state_json(raw).expect("parse without memory_mcp");
    assert!(snap.memory_mcp.is_none());
    assert_eq!(snap.systemd.failed_units.len(), 2);

    let files = generate_all(&snap).expect("generate without memory_mcp");
    assert!(files["tier1-hub.d2"].contains("n/a (not collected)"));
    assert!(!files["tier1-hub.d2"].contains("0 entities"));
    assert!(files["tier1-hub.d2"].contains("active_timers: 34 / failed: 2"));
    assert!(files["index.html"].contains("const mem = st.memory_mcp ?? null;"));
}

#[test]
fn handles_unreachable_memory_mcp() {
    let mut snap = sample_snapshot();
    snap.memory_mcp = Some(MemoryMcp {
        reachable: false,
        entities: 0,
        relations: 0,
        last_updated: None,
        checked_at: "2026-12-12T13:00:00+09:00".to_string(),
    });
    let files = generate_all(&snap).expect("generate unreachable");
    assert!(files["tier1-hub.d2"].contains("unreachable"));
    assert!(!files["tier1-hub.d2"].contains("0 entities"));
}

#[test]
fn escapes_script_breakout_xss_and_d2_labels() {
    let mut snap = sample_snapshot();
    snap.generated_at = "2026-12-12\"</script><img src=x onerror=alert(1)>\u{2028}".to_string();
    snap.repos[0].branch = "feat/</script><svg onload=alert(1)>".to_string();
    let files = generate_all(&snap).expect("generate escaped");
    assert!(!files["index.html"].contains("</script><img"));
    assert!(!files["index.html"].contains("</script><svg"));
    assert!(files["index.html"].contains("\\u003c/script\\u003e"));
    assert!(files["index.html"].contains("\\u2028"));
    assert!(files["tier1-hub.d2"].contains("\\\""));
}

#[test]
fn rejects_invalid_or_incomplete_state_json() {
    assert!(parse_state_json("not json").is_err());
    assert!(parse_state_json("{}").is_err());
    assert!(parse_state_json(
            r#"{"generated_at":"","harnesses":[],"systemd":{"failed_units":[],"active_timers":0},"repos":[]}"#
        )
        .is_err());
}

#[test]
fn atomic_write_and_check_detect_drift() {
    let dir = std::env::temp_dir().join(format!("hub-arch-check-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let snap = sample_snapshot();
    let count = write_architecture(&dir, &snap).expect("write");
    assert_eq!(count, 3);
    assert_eq!(check_architecture(&dir, &snap).expect("check ok"), 3);

    fs::write(dir.join("tier1-hub.d2"), "drifted\n").expect("corrupt");
    let err = check_architecture(&dir, &snap).expect_err("must detect drift");
    assert!(err.contains("tier1-hub.d2 (content drift)"));
    let _ = fs::remove_dir_all(&dir);
}
