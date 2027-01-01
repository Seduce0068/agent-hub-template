//! Zero-dependency deterministic YAML snapshot tests for Tier 1 architecture
//! HTML viewer, D2 diagram, and JSON catalog generation in `hub-collect`.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use super::*;

fn yaml_quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn extract_tag_texts(html: &str, open: &str, close: &str) -> Vec<String> {
    let mut results = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find(open) {
        let after_open = &rest[start + open.len()..];
        let Some(end) = after_open.find(close) else {
            break;
        };
        results.push(after_open[..end].trim().to_string());
        rest = &after_open[end + close.len()..];
    }
    results
}

fn extract_attr_values(html: &str, attr_prefix: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut ordered = Vec::new();
    let mut rest = html;
    while let Some(pos) = rest.find(attr_prefix) {
        let after = &rest[pos + attr_prefix.len()..];
        let Some(end) = after.find('"') else {
            break;
        };
        let value = after[..end].to_string();
        if seen.insert(value.clone()) {
            ordered.push(value);
        }
        rest = &after[end + 1..];
    }
    ordered
}

fn sample_arch_snapshot() -> ArchSnapshot {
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

fn capture_arch_bundle_snapshot(snap: &ArchSnapshot) -> String {
    let files = generate_all(snap).expect("generate_all");
    let html = &files["index.html"];
    let d2 = &files["tier1-hub.d2"];
    let json_raw = &files["tier1-architecture.json"];
    let json: Value = serde_json::from_str(json_raw).expect("valid tier1-architecture.json");

    let title = extract_tag_texts(html, "<title>", "</title>")
        .into_iter()
        .next()
        .unwrap_or_default();
    let tab_ids: Vec<String> = extract_attr_values(html, "id=\"tab-")
        .into_iter()
        .map(|s| format!("tab-{s}"))
        .collect();

    let mut out = String::new();
    let _ = writeln!(out, "generated_files:");
    for k in files.keys() {
        let _ = writeln!(out, "  - {}", yaml_quote(k));
    }
    let _ = writeln!(out, "html_security:");
    let _ = writeln!(out, "  has_inner_html: {}", html.contains(".innerHTML"));
    let _ = writeln!(out, "  has_eval: {}", html.contains("eval("));
    let _ = writeln!(
        out,
        "  has_external_asset_tag: {}",
        html.contains("src=\"http") || html.contains("href=\"http")
    );
    let _ = writeln!(
        out,
        "  has_csp_meta: {}",
        html.contains("Content-Security-Policy")
    );
    let _ = writeln!(
        out,
        "  uses_create_element_ns: {}",
        html.contains("createElementNS")
    );
    let _ = writeln!(
        out,
        "  has_viewport_fit_cover: {}",
        html.contains("viewport-fit=cover")
    );
    let _ = writeln!(out, "html_structure:");
    let _ = writeln!(out, "  title: {}", yaml_quote(&title));
    let _ = writeln!(out, "  tab_ids:");
    for t in &tab_ids {
        let _ = writeln!(out, "    - {}", yaml_quote(t));
    }
    let _ = writeln!(out, "json_contract:");
    let _ = writeln!(
        out,
        "  domain_zone: {}",
        yaml_quote(json["domainZone"].as_str().unwrap_or_default())
    );
    let _ = writeln!(
        out,
        "  has_public_hosts: {}",
        json["publicHosts"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
    let _ = writeln!(
        out,
        "  has_pc_bridge_tools: {}",
        json["pcBridgeTools"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
    let _ = writeln!(
        out,
        "  harness_count: {}",
        json["stateSnapshot"]["harnesses"]
            .as_array()
            .map_or(0, |a| a.len())
    );
    let _ = writeln!(
        out,
        "  repo_count: {}",
        json["stateSnapshot"]["repos"]
            .as_array()
            .map_or(0, |a| a.len())
    );
    let _ = writeln!(out, "d2_contract:");
    let _ = writeln!(out, "  has_domain_zone: {}", d2.contains(DOMAIN_ZONE));
    let _ = writeln!(
        out,
        "  has_native_pc_bridge: {}",
        d2.contains("Native Pc Bridge MCP / HTTPS Bearer")
    );
    let _ = writeln!(
        out,
        "  has_timers_summary: {}",
        d2.contains(&format!(
            "active_timers: {} / failed: {}",
            snap.systemd.active_timers,
            snap.systemd.failed_units.len()
        ))
    );
    let _ = writeln!(
        out,
        "  memory_label_state: {}",
        yaml_quote(if d2.contains("n/a (not collected)") {
            "not_collected"
        } else if d2.contains("unreachable") {
            "unreachable"
        } else if d2.contains("entities /") {
            "reachable"
        } else {
            "unknown"
        })
    );
    out
}

fn snapshot_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("snapshots")
        .join(format!("{name}.snap.yaml"))
}

fn assert_semantic_snapshot(name: &str, actual: &str) {
    let path = snapshot_path(name);
    if std::env::var("UPDATE_SNAPSHOTS").ok().as_deref() == Some("1") {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create snapshot directory");
        }
        fs::write(&path, actual).expect("write golden snapshot");
        return;
    }

    let expected = fs::read_to_string(&path).unwrap_or_else(|err| {
        panic!(
            "missing golden snapshot {} ({err}); run with UPDATE_SNAPSHOTS=1 to generate",
            path.display()
        )
    });
    assert_eq!(
        normalize_line_endings(actual),
        normalize_line_endings(&expected),
        "semantic arch snapshot mismatch for {name} (run with UPDATE_SNAPSHOTS=1 to update)"
    );
}

fn normalize_line_endings(text: &str) -> String {
    text.replace("\r\n", "\n")
}

#[test]
fn semantic_snapshot_arch_viewer_and_d2_contract() {
    let snap = sample_arch_snapshot();
    let yaml = capture_arch_bundle_snapshot(&snap);
    assert!(
        yaml.contains("has_inner_html: false")
            && yaml.contains("has_eval: false")
            && yaml.contains("has_external_asset_tag: false")
            && yaml.contains("has_csp_meta: true"),
        "arch HTML security invariants violated:\n{yaml}"
    );
    assert_semantic_snapshot("arch_viewer_and_d2_contract", &yaml);
}

#[test]
fn semantic_snapshot_arch_degraded_memory_states() {
    let mut missing = sample_arch_snapshot();
    missing.memory_mcp = None;
    missing.systemd.failed_units = vec!["foo.service".to_string()];

    let mut unreachable = sample_arch_snapshot();
    unreachable.memory_mcp = Some(MemoryMcp {
        reachable: false,
        entities: 0,
        relations: 0,
        last_updated: None,
        checked_at: "2026-12-12T13:00:00+09:00".to_string(),
    });

    let mut combined = String::new();
    let _ = writeln!(combined, "missing_memory_mcp:");
    for line in capture_arch_bundle_snapshot(&missing).lines() {
        let _ = writeln!(combined, "  {line}");
    }
    let _ = writeln!(combined, "unreachable_memory_mcp:");
    for line in capture_arch_bundle_snapshot(&unreachable).lines() {
        let _ = writeln!(combined, "  {line}");
    }
    assert_semantic_snapshot("arch_degraded_memory_states", &combined);
}

#[test]
fn semantic_snapshot_detects_xss_escape_and_state_drift() {
    let base = sample_arch_snapshot();
    let mut xss = base.clone();
    xss.generated_at = "2026-12-12\"</script><img src=x onerror=alert(1)>".to_string();
    xss.systemd.failed_units = vec!["broken.service".to_string()];

    let files = generate_all(&xss).expect("generate xss");
    assert!(!files["index.html"].contains("</script><img"));
    assert!(files["index.html"].contains("\\u003c/script\\u003e"));

    let snap_base = capture_arch_bundle_snapshot(&base);
    let snap_xss = capture_arch_bundle_snapshot(&xss);
    assert_eq!(
        snap_base.contains("has_inner_html: false"),
        snap_xss.contains("has_inner_html: false")
    );
    assert_ne!(
        files["tier1-hub.d2"].contains("failed: 0"),
        files["tier1-hub.d2"].contains("failed: 1")
    );
}

#[test]
fn normalize_line_endings_converts_crlf_to_lf() {
    assert_eq!(normalize_line_endings("a\r\nb\r\n"), "a\nb\n");
    assert_eq!(normalize_line_endings("a\nb\n"), "a\nb\n");
}
