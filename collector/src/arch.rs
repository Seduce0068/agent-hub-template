use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::filter;
use crate::model::{Harness, MemoryMcp, Repo, Snapshot, Systemd};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArchSnapshot {
    pub generated_at: String,
    pub harnesses: Vec<Harness>,
    pub systemd: Systemd,
    pub repos: Vec<Repo>,
    #[serde(default)]
    pub memory_mcp: Option<MemoryMcp>,
}

impl From<&Snapshot> for ArchSnapshot {
    fn from(snapshot: &Snapshot) -> Self {
        Self {
            generated_at: snapshot.generated_at.clone(),
            harnesses: snapshot.harnesses.clone(),
            systemd: snapshot.systemd.clone(),
            repos: snapshot.repos.clone(),
            memory_mcp: Some(snapshot.memory_mcp.clone()),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
struct ToolSpec {
    name: &'static str,
    category: &'static str,
    description: &'static str,
}

#[derive(Debug, Clone, Serialize)]
struct GatedToolSpec {
    name: &'static str,
    status: &'static str,
    reason: &'static str,
}

#[derive(Debug, Clone, Serialize)]
struct PublicHostSpec {
    host: &'static str,
    category: &'static str,
    route: &'static str,
    auth: &'static str,
    target: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Tier1ArchitectureDocument<'a> {
    schema_version: &'static str,
    tier: &'static str,
    domain_zone: &'static str,
    state_snapshot: &'a ArchSnapshot,
    public_hosts_count: usize,
    public_hosts: Vec<PublicHostSpec>,
    pc_bridge_tools_count: usize,
    pc_bridge_tools: Vec<ToolSpec>,
    gated_tools: Vec<GatedToolSpec>,
}

pub const DOMAIN_ZONE: &str = "example.invalid";

pub const PUBLIC_HOSTS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "app.example.invalid",
        "web",
        "Cloudflare Tunnel -> Caddy + oauth2-proxy",
        "Passkey (Pocket ID)",
        "DSH Web UI & /arch/tier0/, /arch/tier1/ viewers",
    ),
    (
        "code.example.invalid",
        "web",
        "Cloudflare Tunnel -> Caddy + oauth2-proxy",
        "Passkey (Pocket ID)",
        "OpenCode Web UI (127.0.0.1:49374)",
    ),
    (
        "ha-api.example.invalid",
        "api",
        "Cloudflare Tunnel + Access",
        "Access Service Token + HA Token",
        "Home Assistant API origin (127.0.0.1:8123)",
    ),
    (
        "ha-app.example.invalid",
        "web",
        "Cloudflare Tunnel + mTLS WAF",
        "Cloudflare mTLS Client Cert",
        "Home Assistant Companion App (Android)",
    ),
    (
        "ha.example.invalid",
        "web",
        "Cloudflare Tunnel -> Caddy + oauth2-proxy",
        "Passkey (Pocket ID)",
        "Home Assistant Web UI (browser)",
    ),
    (
        "id.example.invalid",
        "web",
        "Cloudflare Tunnel -> Caddy",
        "Pocket ID (WebAuthn IdP)",
        "Passkey Identity Provider & OIDC discovery (127.0.0.1:14111)",
    ),
    (
        "jarvis-gw.example.invalid",
        "mcp",
        "Cloudflare Worker",
        "OAuth 2.1",
        "Jarvis Remote MCP Gateway (Gemini App)",
    ),
    (
        "jarvis-mcp.example.invalid",
        "mcp",
        "Cloudflare Tunnel + Access",
        "Access Service Token",
        "Jarvis Local MCP origin (127.0.0.1:8082)",
    ),
    (
        "mcp.example.invalid",
        "mcp",
        "Cloudflare Worker",
        "OAuth 2.1",
        "Home Assistant MCP Relay",
    ),
    (
        "memory-gw.example.invalid",
        "mcp",
        "Cloudflare Worker",
        "OAuth 2.1",
        "Shared Memory MCP Gateway (Gemini App)",
    ),
    (
        "memory-mcp.example.invalid",
        "mcp",
        "Cloudflare Worker + Durable Object",
        "Static Token (per-IP 120req/10s)",
        "Shared Memory MCP (DSH / OpenCode / Antigravity)",
    ),
    (
        "muse-relay.example.invalid",
        "api",
        "Cloudflare Worker",
        "Relay Token",
        "Muse Cloud VM -> Home Assistant API Relay",
    ),
    (
        "pc-bridge.example.invalid",
        "mcp",
        "Cloudflare Tunnel + Access",
        "Access Service Token + X-Bridge-Token",
        "pc-bridge-mcp.service origin (127.0.0.1:8088)",
    ),
    (
        "pc-gw.example.invalid",
        "mcp",
        "Cloudflare Worker (pc-bridge-gw)",
        "OAuth 2.1 / SEP-1046 ES256 M2M",
        "PC Bridge Remote MCP (/mcp) & CLI (/cli/*) Gateway",
    ),
    (
        "search.example.invalid",
        "web",
        "Cloudflare Tunnel -> Caddy + oauth2-proxy",
        "Passkey (Pocket ID)",
        "RustXNG Web Search UI",
    ),
    (
        "ssh.example.invalid",
        "infra",
        "Cloudflare Tunnel + Access",
        "Access Service Token",
        "Kubuntu Local SSH (localhost:22)",
    ),
];

pub const PC_BRIDGE_TOOLS: &[(&str, &str, &str)] = &[
    (
        "hub.get_state",
        "hub",
        "Read Tier 1 state/current.json, context.md, and recent ledger (RO)",
    ),
    (
        "hub.memory_search",
        "hub",
        "Search Tier 1 memory Markdown files (RO, skips secret lines)",
    ),
    (
        "pc.dsh_ask",
        "dsh",
        "Synchronous read-only local DSH headless query (90s cap)",
    ),
    (
        "pc.dsh_run_cancel",
        "dsh",
        "Cancel a running async local DSH headless job by job_id",
    ),
    (
        "pc.dsh_run_start",
        "dsh",
        "Start async local DSH headless job (max 2 concurrent, 30..=1800s)",
    ),
    (
        "pc.dsh_run_status",
        "dsh",
        "Poll async DSH headless job status/output or list recent jobs",
    ),
    (
        "pc.git_diff",
        "pc",
        "Show git diff --stat and diff (capped 64KB) in allowed roots",
    ),
    (
        "pc.git_status",
        "pc",
        "Show git status --short --branch and last 5 commits in allowed roots",
    ),
    (
        "pc.list_dir",
        "pc",
        "List entries in an allowed workspace directory",
    ),
    (
        "pc.notify",
        "pc",
        "Send desktop notification on local Kubuntu PC via notify-send",
    ),
    (
        "pc.read_file",
        "pc",
        "Read UTF-8 text file slice (up to 64KB) inside allowed roots",
    ),
    (
        "pc.system_status",
        "pc",
        "Get Kubuntu PC uptime, loadavg, memory, disk, and service status",
    ),
    (
        "phone.list_files",
        "phone",
        "List /sdcard/Download or /sdcard/Documents via LAN ADB",
    ),
    (
        "phone.notify",
        "phone",
        "Send notification to Galaxy S26 Ultra via HA mobile_app / ntfy",
    ),
    (
        "phone.status",
        "phone",
        "Get Galaxy S26 Ultra battery, display, foreground app via LAN ADB",
    ),
];

pub fn load_state(hub_root: &Path) -> Result<ArchSnapshot, String> {
    if filter::is_sensitive_path(hub_root) {
        return Err("hub path is sensitive".to_string());
    }
    let state_path = hub_root.join("state").join("current.json");
    let raw = fs::read_to_string(&state_path)
        .map_err(|error| format!("read {}: {error}", state_path.display()))?;
    parse_state_json(&raw)
}

pub fn parse_state_json(raw: &str) -> Result<ArchSnapshot, String> {
    let snapshot: ArchSnapshot =
        serde_json::from_str(raw).map_err(|error| format!("parse state/current.json: {error}"))?;
    if snapshot.generated_at.trim().is_empty() {
        return Err("state/current.json missing non-empty generated_at".to_string());
    }
    Ok(snapshot)
}

pub fn generate_all(snapshot: &ArchSnapshot) -> Result<BTreeMap<&'static str, String>, String> {
    let json = build_tier1_json(snapshot)?;
    let d2 = build_tier1_d2(snapshot);
    let html = build_tier1_html(&json, &d2)?;

    for (name, content) in [
        ("tier1-architecture.json", &json),
        ("tier1-hub.d2", &d2),
        ("index.html", &html),
    ] {
        if filter::contains_sensitive_text(content) {
            return Err(format!("refusing to emit sensitive text in {name}"));
        }
    }

    let mut files = BTreeMap::new();
    files.insert("tier1-architecture.json", json);
    files.insert("tier1-hub.d2", d2);
    files.insert("index.html", html);
    Ok(files)
}

pub fn write_architecture(out_dir: &Path, snapshot: &ArchSnapshot) -> Result<usize, String> {
    if filter::is_sensitive_path(out_dir) {
        return Err("output path is sensitive".to_string());
    }
    let generated = generate_all(snapshot)?;
    fs::create_dir_all(out_dir)
        .map_err(|error| format!("create {}: {error}", out_dir.display()))?;
    for (name, content) in &generated {
        atomic_write(&out_dir.join(name), content)?;
    }
    Ok(generated.len())
}

pub fn check_architecture(out_dir: &Path, snapshot: &ArchSnapshot) -> Result<usize, String> {
    let generated = generate_all(snapshot)?;
    let mut drifted = Vec::new();
    for (name, expected) in &generated {
        let path = out_dir.join(name);
        match fs::read_to_string(&path) {
            Ok(actual) if actual == *expected => {}
            Ok(_) => drifted.push(format!("{name} (content drift)")),
            Err(_) => drifted.push(format!("{name} (missing)")),
        }
    }
    if !drifted.is_empty() {
        return Err(format!(
            "Tier 1 architecture drift:\n  - {}",
            drifted.join("\n  - ")
        ));
    }
    Ok(generated.len())
}

pub(crate) fn atomic_write(path: &Path, content: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("missing parent directory for {}", path.display()))?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("invalid file name for {}", path.display()))?;
    let tmp_path = parent.join(format!(".{file_name}.tmp.{}", std::process::id()));
    fs::write(&tmp_path, content)
        .map_err(|error| format!("write temp {}: {error}", tmp_path.display()))?;
    if let Err(error) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("rename to {}: {error}", path.display()));
    }
    Ok(())
}

fn build_tier1_json(snapshot: &ArchSnapshot) -> Result<String, String> {
    let public_hosts: Vec<PublicHostSpec> = PUBLIC_HOSTS
        .iter()
        .map(|&(host, category, route, auth, target)| PublicHostSpec {
            host,
            category,
            route,
            auth,
            target,
        })
        .collect();
    let tools: Vec<ToolSpec> = PC_BRIDGE_TOOLS
        .iter()
        .map(|&(name, category, description)| ToolSpec {
            name,
            category,
            description,
        })
        .collect();
    let doc = Tier1ArchitectureDocument {
        schema_version: "1.1.0",
        tier: "tier1-private",
        domain_zone: DOMAIN_ZONE,
        state_snapshot: snapshot,
        public_hosts_count: PUBLIC_HOSTS.len(),
        public_hosts,
        pc_bridge_tools_count: PC_BRIDGE_TOOLS.len(),
        pc_bridge_tools: tools,
        gated_tools: vec![
            GatedToolSpec {
                name: "hub.log_event",
                status: "403-gated",
                reason: "Write operations blocked at pc-bridge-gw",
            },
            GatedToolSpec {
                name: "hub.memory_upsert",
                status: "403-gated",
                reason: "Write operations blocked at pc-bridge-gw",
            },
        ],
    };
    let mut rendered = serde_json::to_string_pretty(&doc)
        .map_err(|error| format!("serialize tier1 architecture json: {error}"))?;
    rendered.push('\n');
    Ok(rendered)
}

fn escape_d2_label(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '$' => out.push_str("\\$"),
            '\n' | '\r' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn build_tier1_d2(snapshot: &ArchSnapshot) -> String {
    let tool_count = PC_BRIDGE_TOOLS.len();
    let host_count = PUBLIC_HOSTS.len();
    let gen_at = escape_d2_label(&snapshot.generated_at);
    let timers = snapshot.systemd.active_timers;
    let failed = snapshot.systemd.failed_units.len();

    let memory_label = match &snapshot.memory_mcp {
        Some(mem) if mem.reachable => {
            let updated = escape_d2_label(mem.last_updated.as_deref().unwrap_or("unknown"));
            format!(
                "Memory MCP (memory-mcp.example.invalid)\\n{} entities / {} relations\\nupdated: {updated}",
                mem.entities, mem.relations
            )
        }
        Some(mem) => {
            let checked = escape_d2_label(&mem.checked_at);
            format!("Memory MCP (memory-mcp.example.invalid)\\nunreachable\\nchecked: {checked}")
        }
        None => "Memory MCP (memory-mcp.example.invalid)\\nn/a (not collected)".to_string(),
    };

    format!(
        r#"# Deterministic Tier 1 Private Hub Architecture
# Render: d2 --layout=elk --theme=200 tier1-hub.d2 tier1-hub.svg
direction: right

clients: "Authenticated Remote Clients" {{
  gemini: "Gemini Task\nNative Pc Bridge MCP / HTTPS Bearer" {{ style.border-radius: 10 }}
  muse: "Muse Cloud VM\nPc Gw (hub.* RO allowlist)" {{ style.border-radius: 10 }}
  browser: "Mobile / Desktop Browser\nGalaxy S26 Ultra (5G/Wi-Fi + AdGuard)" {{ style.border-radius: 10 }}
}}

edge: "Cloudflare Edge & DNS (example.invalid — free pp.ua, {host_count} hosts)" {{
  pc_gw: "pc-bridge-gw (pc-gw.example.invalid)\nALLOWED_TOOLS: {tool_count} tools\nhub.log_event / hub.memory_upsert: 403-gated" {{ shape: hexagon }}
  passkey_gw: "passkey-gateway (Caddy + Pocket ID)\napp / code / id / ha .example.invalid\n/arch/tier0/ & /arch/tier1/" {{ shape: hexagon }}
}}

local_hub: "Kubuntu Local Tier 1 Services" {{
  pc_mcp: "pc-bridge-mcp.service\npc-bridge.example.invalid -> 127.0.0.1:8088\nPC_BRIDGE_ALLOW_ACTIONS=true" {{ style.border-radius: 10 }}
  dsh_hl: "dsh --profile headless\nmuse-ember-1.1-free (effort: max)" {{ style.border-radius: 10 }}
  systemd: "systemd --user\nactive_timers: {timers} / failed: {failed}" {{ style.border-radius: 10 }}
  phone: "Galaxy S26 Ultra\nWireless ADB (LAN) + HA" {{ style.border-radius: 10 }}
}}

stores: "Tier 1 State & Memory Stores" {{
  agent_hub: "<owner>/agent-hub (Private)\nstate/current.json ({gen_at})" {{ style.border-radius: 10 }}
  memory_mcp: "{memory_label}" {{ style.border-radius: 10 }}
}}

clients.gemini -> edge.pc_gw: "{tool_count} tools"
clients.muse -> edge.pc_gw: "hub.get_state / memory_search"
clients.browser -> edge.passkey_gw: "HTTPS + Passkey (example.invalid)"
edge.pc_gw -> local_hub.pc_mcp: "Cloudflare Tunnel (pc-bridge.example.invalid)"
edge.passkey_gw -> stores.agent_hub: "/arch/tier1/ (:ro)"
local_hub.pc_mcp -> local_hub.dsh_hl: "pc.dsh_run_*"
local_hub.pc_mcp -> local_hub.systemd: "pc.system_status"
local_hub.pc_mcp -> local_hub.phone: "phone.*"
local_hub.pc_mcp -> stores.agent_hub: "hub.* (RO)"
local_hub.systemd -> stores.agent_hub: "hub-collect 05:10"
stores.agent_hub -> stores.memory_mcp: "freshness probe"
"#
    )
}

fn escape_inline_script_json(raw_json: &str) -> String {
    let mut out = String::with_capacity(raw_json.len());
    for ch in raw_json.chars() {
        match ch {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out
}

fn build_tier1_html(tier1_json: &str, d2_src: &str) -> Result<String, String> {
    let tool_count = PC_BRIDGE_TOOLS.len();
    let host_count = PUBLIC_HOSTS.len();
    let safe_json = escape_inline_script_json(tier1_json.trim());
    let d2_json = serde_json::to_string(d2_src)
        .map_err(|error| format!("serialize d2 literal for html: {error}"))?;
    let safe_d2_literal = escape_inline_script_json(&d2_json);

    Ok(format!(
        r##"<!DOCTYPE html>
<html lang="ja" data-theme="dark">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0, viewport-fit=cover" />
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline';" />
  <title>Tier 1 Unified PC Hub — Live Deterministic View</title>
  <style>
    :root {{
      --bg: #0b0e14; --subtle: #111623; --surface: #151c2c; --hover: #1c253a;
      --border: #26324a; --border-strong: #394a6d;
      --text: #e6edf5; --muted: #93a1b8; --accent: #6366f1; --accent-soft: rgba(99,102,241,.16);
      --ok: #10b981; --warn: #f59e0b; --err: #f43f5e; --edge-out: #818cf8; --edge-in: #10b981;
      --font-sans: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
      --font-mono: "JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, monospace;
    }}
    [data-theme="light"] {{
      --bg: #f6f8fb; --subtle: #eef2f7; --surface: #ffffff; --hover: #f1f5f9;
      --border: #d8e0ec; --border-strong: #94a3b8; --text: #0f172a; --muted: #475569;
      --accent-soft: rgba(99,102,241,.12);
    }}
    * {{ box-sizing: border-box; margin: 0; padding: 0; }}
    html, body {{ overflow-x: clip; }}
    body {{
      font-family: var(--font-sans); background: var(--bg); color: var(--text);
      line-height: 1.5; padding-bottom: calc(24px + env(safe-area-inset-bottom));
    }}
    header {{
      position: sticky; top: 0; z-index: 30;
      background: var(--surface); border-bottom: 1px solid var(--border);
      padding: 10px max(14px, env(safe-area-inset-left)) 10px max(14px, env(safe-area-inset-right));
    }}
    .hdr-inner {{
      max-width: 1320px; margin: 0 auto;
      display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px;
    }}
    .brand {{ min-width: 0; }}
    h1 {{ font-size: 15.5px; line-height: 1.25; }}
    .sub {{
      font-family: var(--font-mono); font-size: 11px; color: var(--muted);
      white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 100%;
    }}
    .tabs {{
      display: flex; align-items: center; gap: 6px;
      overflow-x: auto; flex-wrap: nowrap; scrollbar-width: none; -webkit-overflow-scrolling: touch;
      max-width: 100%; padding-bottom: 2px;
    }}
    .tabs::-webkit-scrollbar {{ display: none; }}
    button, .input {{
      font-family: inherit; font-size: 12.5px; font-weight: 600;
      border-radius: 9px; border: 1px solid var(--border);
      background: var(--subtle); color: var(--text);
    }}
    button {{
      padding: 7px 12px; cursor: pointer; white-space: nowrap; flex-shrink: 0;
      min-height: 36px; transition: background .15s, border-color .15s;
    }}
    button:hover {{ background: var(--hover); }}
    button.active {{ background: var(--accent); border-color: var(--accent); color: #fff; }}
    button.ghost {{ background: transparent; }}
    .input {{
      font-weight: 400; padding: 8px 11px; min-height: 38px; width: 100%; outline: none;
    }}
    .input:focus {{ border-color: var(--accent); }}
    main {{
      max-width: 1320px; margin: 0 auto;
      padding: 14px max(14px, env(safe-area-inset-left)) 28px max(14px, env(safe-area-inset-right));
    }}
    .kpis {{
      display: grid; grid-template-columns: repeat(4, minmax(0, 1fr));
      gap: 10px; margin-bottom: 14px;
    }}
    .card {{
      background: var(--surface); border: 1px solid var(--border);
      border-radius: 12px; padding: 14px; min-width: 0;
    }}
    .kpi-card {{ padding: 12px 14px; }}
    .kpi-v {{ font-size: 19px; font-weight: 700; font-family: var(--font-mono); margin: 2px 0; }}
    .mono {{ font-family: var(--font-mono); font-size: 11.5px; color: var(--muted); }}
    .badge {{
      display: inline-flex; align-items: center; gap: 4px;
      font-family: var(--font-mono); font-size: 11px; font-weight: 600;
      padding: 2px 8px; border-radius: 999px; border: 1px solid var(--border);
      background: var(--subtle); color: var(--text);
    }}
    .badge.ok {{ color: var(--ok); border-color: rgba(16,185,129,.45); }}
    .badge.warn {{ color: var(--warn); border-color: rgba(245,158,11,.45); }}
    .badge.err {{ color: var(--err); border-color: rgba(244,63,94,.45); }}
    .panel {{ display: none; }}
    .panel.active {{ display: block; }}
    .arch-grid {{
      display: grid; grid-template-columns: minmax(0, 1fr) 330px; gap: 14px; align-items: start;
    }}
    .toolbar {{
      display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between;
      gap: 8px; margin-bottom: 10px;
    }}
    .btn-group {{ display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }}
    .canvas-wrap {{
      position: relative; overflow: hidden; border: 1px solid var(--border);
      border-radius: 10px; background: var(--subtle);
      height: min(64vh, 560px); min-height: 300px; touch-action: none; user-select: none;
    }}
    .canvas-stage {{
      width: 100%; height: 100%; transform-origin: 0 0; will-change: transform;
    }}
    svg.arch-svg {{ width: 100%; height: 100%; display: block; }}
    .zone {{ fill: var(--bg); stroke: var(--border); stroke-width: 1.2; rx: 12; opacity: .75; }}
    .zone-title {{ font-size: 11px; font-weight: 700; fill: var(--muted); text-transform: uppercase; letter-spacing: .04em; }}
    .node {{ cursor: pointer; transition: opacity .15s; }}
    .node.dim {{ opacity: .22; }}
    .node rect.box {{ fill: var(--surface); stroke: var(--border-strong); stroke-width: 1.5; rx: 10; }}
    .node.sel rect.box {{ stroke: var(--accent); stroke-width: 2.5; }}
    .node text.t {{ font-size: 12.5px; font-weight: 700; fill: var(--text); }}
    .node text.s {{ font-size: 10.5px; fill: var(--muted); font-family: var(--font-mono); }}
    .edge {{ fill: none; stroke: #64748b; stroke-width: 1.5; opacity: .55; }}
    .edge.dim {{ opacity: .1; }}
    .edge.out {{ stroke: var(--edge-out); stroke-width: 2.4; opacity: 1; }}
    .edge.in {{ stroke: var(--edge-in); stroke-width: 2.4; opacity: 1; }}
    .hint {{ font-size: 11.5px; color: var(--muted); margin-top: 8px; }}
    .list-view {{ display: none; gap: 10px; flex-direction: column; }}
    .list-view.active {{ display: flex; }}
    .zone-block {{ border: 1px solid var(--border); border-radius: 10px; padding: 10px; background: var(--subtle); }}
    .zone-block h3 {{ font-size: 11.5px; color: var(--muted); text-transform: uppercase; margin-bottom: 8px; }}
    .node-list {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 220px), 1fr)); gap: 8px; }}
    .node-btn {{
      text-align: left; display: flex; flex-direction: column; gap: 2px;
      padding: 10px 12px; border-radius: 9px; background: var(--surface);
      border: 1px solid var(--border); white-space: normal;
    }}
    .node-btn.sel {{ border-color: var(--accent); background: var(--accent-soft); }}
    .kv {{
      display: flex; justify-content: space-between; align-items: baseline; gap: 8px;
      padding: 7px 9px; background: var(--subtle); border-radius: 7px; margin-top: 6px; font-size: 12px;
      flex-wrap: wrap;
    }}
    .conn-list {{ display: flex; flex-direction: column; gap: 6px; margin-top: 8px; }}
    .conn-btn {{
      text-align: left; display: flex; justify-content: space-between; align-items: center; gap: 8px;
      width: 100%; padding: 8px 10px; font-size: 12px; white-space: normal;
    }}
    .two-col {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr)); gap: 14px; }}
    .controls-row {{ display: flex; flex-wrap: wrap; gap: 8px; align-items: center; margin: 10px 0 12px; }}
    .controls-row .input {{ flex: 1 1 200px; }}
    .pills {{ display: flex; flex-wrap: wrap; gap: 6px; }}
    .pills button {{ border-radius: 999px; }}
    .table-wrap {{ overflow-x: auto; -webkit-overflow-scrolling: touch; }}
    table {{ width: 100%; border-collapse: collapse; font-size: 12.5px; }}
    th, td {{ text-align: left; padding: 9px 10px; border-bottom: 1px solid var(--border); vertical-align: top; }}
    th {{ color: var(--muted); font-size: 11px; text-transform: uppercase; white-space: nowrap; }}
    pre {{
      background: var(--subtle); border: 1px solid var(--border); border-radius: 9px;
      padding: 12px; font-family: var(--font-mono); font-size: 11.5px; overflow: auto;
      max-height: 60vh; white-space: pre;
    }}
    .sec-hdr {{
      display: flex; justify-content: space-between; align-items: center; gap: 8px;
      margin-bottom: 8px; flex-wrap: wrap;
    }}
    h2 {{ font-size: 14.5px; }}
    @media (max-width: 920px) {{
      .arch-grid {{ grid-template-columns: 1fr; }}
    }}
    @media (max-width: 720px) {{
      .kpis {{ grid-template-columns: repeat(2, minmax(0, 1fr)); }}
      .canvas-wrap {{ height: 52vh; min-height: 280px; }}
    }}
    @media (max-width: 640px) {{
      .stack-table thead {{ display: none; }}
      .stack-table, .stack-table tbody, .stack-table tr, .stack-table td {{ display: block; width: 100%; }}
      .stack-table tr {{
        border: 1px solid var(--border); border-radius: 9px; padding: 8px 10px;
        margin-bottom: 8px; background: var(--subtle);
      }}
      .stack-table td {{
        border: 0; padding: 3px 0; display: flex; justify-content: space-between; gap: 10px;
      }}
      .stack-table td::before {{
        content: attr(data-label); color: var(--muted); font-size: 11px;
        font-family: var(--font-mono); flex-shrink: 0;
      }}
      .stack-table td.desc-cell {{ display: block; padding-top: 5px; color: var(--text); }}
      .stack-table td.desc-cell::before {{ display: block; margin-bottom: 2px; }}
    }}
    @media (pointer: coarse) {{
      button {{ min-height: 42px; padding: 8px 13px; }}
      .input {{ min-height: 42px; font-size: 14px; }}
    }}
  </style>
</head>
<body>
  <header>
    <div class="hdr-inner">
      <div class="brand">
        <h1>Tier 1 Unified PC Hub</h1>
        <div class="sub" id="hdrMeta"></div>
      </div>
      <nav class="tabs" aria-label="View sections">
        <button class="active" data-tab="diagram" type="button">Diagram</button>
        <button data-tab="domains" type="button">Domains ({host_count})</button>
        <button data-tab="tools" type="button">Tools ({tool_count})</button>
        <button data-tab="repos" type="button">Repos &amp; Harnesses</button>
        <button data-tab="raw" type="button">D2 / JSON</button>
        <button id="themeBtn" class="ghost" type="button">Light</button>
      </nav>
    </div>
  </header>

  <main>
    <section class="kpis" id="kpis"></section>

    <section class="panel active" id="tab-diagram">
      <div class="arch-grid">
        <div class="card">
          <div class="toolbar">
            <div class="btn-group">
              <button class="active" id="modeDiagramBtn" type="button">Diagram</button>
              <button id="modeListBtn" type="button">List</button>
            </div>
            <div class="btn-group" id="zoomControls">
              <button id="zoomOutBtn" type="button" aria-label="Zoom out">−</button>
              <button id="zoomResetBtn" type="button">100%</button>
              <button id="zoomInBtn" type="button" aria-label="Zoom in">+</button>
              <button id="zoomFitBtn" type="button">Fit</button>
            </div>
          </div>
          <div class="canvas-wrap" id="canvasWrap">
            <div class="canvas-stage" id="canvasStage">
              <svg class="arch-svg" id="tier1Svg" viewBox="0 0 960 560" role="img" aria-label="Tier 1 Unified PC Hub Topology"></svg>
            </div>
          </div>
          <div class="list-view" id="nodeListView"></div>
          <div class="hint" id="canvasHint">ノードをタップして接続と稼働状態を確認できます。ドラッグ移動・ピンチズーム対応。</div>
        </div>
        <aside class="card" id="inspector"></aside>
      </div>
    </section>

    <section class="panel" id="tab-domains">
      <div class="card" style="margin-bottom:14px;">
        <div class="sec-hdr">
          <h2>Public Domain Zone: example.invalid ({host_count} hosts)</h2>
          <span class="badge ok">pp.ua (free) + Cloudflare DNS</span>
        </div>
        <p class="hint" style="margin-top:0;">
          Tier 1（Private）専用の実ホスト一覧です。Tier 0（Public）への同期時は <code>public-sync-manifest.toml</code> により <code>example.invalid</code> へ自動マスクされます。
        </p>
      </div>
      <div class="card">
        <div class="sec-hdr">
          <h2>example.invalid Routing Table</h2>
          <span class="mono" id="hostsCountLabel"></span>
        </div>
        <div class="controls-row">
          <input class="input" id="hostSearch" type="search" placeholder="ホスト名・経路・認証・用途で検索..." aria-label="Search hosts" />
          <div class="pills" id="hostCatPills">
            <button class="active" data-host-cat="all" type="button">all</button>
            <button data-host-cat="web" type="button">web</button>
            <button data-host-cat="mcp" type="button">mcp</button>
            <button data-host-cat="api" type="button">api</button>
            <button data-host-cat="infra" type="button">infra</button>
          </div>
        </div>
        <div class="table-wrap">
          <table class="stack-table">
            <thead><tr><th>Host</th><th>Cat</th><th>Route</th><th>Auth</th><th>Target</th></tr></thead>
            <tbody id="hostsBody"></tbody>
          </table>
        </div>
      </div>
    </section>

    <section class="panel" id="tab-tools">
      <div class="card" style="margin-bottom:14px;">
        <div class="sec-hdr">
          <h2>pc-bridge Allowed Tools ({tool_count})</h2>
          <span class="mono" id="toolsCountLabel"></span>
        </div>
        <div class="controls-row">
          <input class="input" id="toolSearch" type="search" placeholder="ツール名・説明で検索..." aria-label="Search tools" />
          <div class="pills" id="catPills">
            <button class="active" data-cat="all" type="button">all</button>
            <button data-cat="pc" type="button">pc</button>
            <button data-cat="dsh" type="button">dsh</button>
            <button data-cat="phone" type="button">phone</button>
            <button data-cat="hub" type="button">hub</button>
          </div>
        </div>
        <div class="table-wrap">
          <table class="stack-table">
            <thead><tr><th>Tool</th><th>Cat</th><th>Description</th></tr></thead>
            <tbody id="toolsBody"></tbody>
          </table>
        </div>
      </div>
      <div class="card">
        <div class="sec-hdr"><h2>Gated / Blocked Tools</h2></div>
        <div class="table-wrap">
          <table class="stack-table">
            <thead><tr><th>Tool</th><th>Status</th><th>Reason</th></tr></thead>
            <tbody id="gatedBody"></tbody>
          </table>
        </div>
      </div>
    </section>

    <section class="panel" id="tab-repos">
      <div class="two-col">
        <section class="card">
          <div class="sec-hdr"><h2>Tracked Harnesses</h2></div>
          <div class="table-wrap">
            <table class="stack-table">
              <thead><tr><th>Harness</th><th>Unit</th><th>Version</th><th>Data</th></tr></thead>
              <tbody id="harnessesBody"></tbody>
            </table>
          </div>
        </section>
        <section class="card">
          <div class="sec-hdr"><h2>Tracked Repos</h2></div>
          <div class="table-wrap">
            <table class="stack-table">
              <thead><tr><th>Repo</th><th>Branch</th><th>HEAD</th><th>Dirty</th></tr></thead>
              <tbody id="reposBody"></tbody>
            </table>
          </div>
        </section>
      </div>
    </section>

    <section class="panel" id="tab-raw">
      <div class="two-col">
        <section class="card">
          <div class="sec-hdr">
            <h2>tier1-hub.d2</h2>
            <button id="copyD2Btn" type="button">Copy D2</button>
          </div>
          <pre id="d2Pre"></pre>
        </section>
        <section class="card">
          <div class="sec-hdr">
            <h2>tier1-architecture.json</h2>
            <button id="copyJsonBtn" type="button">Copy JSON</button>
          </div>
          <pre id="jsonPre"></pre>
        </section>
      </div>
    </section>
  </main>

  <script>
    const DATA = {safe_json};
    const D2_SRC = {safe_d2_literal};
    const SVG_NS = "http://www.w3.org/2000/svg";
    const st = DATA.stateSnapshot;
    const mem = st.memory_mcp ?? null;
    const memUpdated = mem ? (mem.last_updated ?? "unknown") : "n/a";
    const memValue = mem ? (mem.reachable ? `${{mem.entities}} / ${{mem.relations}}` : "unreachable") : "n/a";
    const memSub = mem ? `reachable: ${{mem.reachable}}` : "not collected";
    const failedCount = st.systemd.failed_units.length;

    function el(tag, className, text) {{
      const node = document.createElement(tag);
      if (className) node.className = className;
      if (text !== undefined && text !== null) node.textContent = String(text);
      return node;
    }}

    function svgEl(tag, attrs, text) {{
      const node = document.createElementNS(SVG_NS, tag);
      if (attrs) {{
        for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, String(v));
      }}
      if (text !== undefined && text !== null) node.textContent = String(text);
      return node;
    }}

    function fmtBytes(bytes) {{
      if (typeof bytes !== "number" || !Number.isFinite(bytes)) return "n/a";
      if (bytes >= 1073741824) return `${{(bytes / 1073741824).toFixed(2)}} GB`;
      if (bytes >= 1048576) return `${{(bytes / 1048576).toFixed(1)}} MB`;
      if (bytes >= 1024) return `${{(bytes / 1024).toFixed(1)}} KB`;
      return `${{bytes}} B`;
    }}

    document.getElementById("hdrMeta").textContent = `zone=${{DATA.domainZone}} (${{DATA.publicHostsCount}} hosts) · generated=${{st.generated_at}} · memory=${{memUpdated}}`;

    const kpisRoot = document.getElementById("kpis");
    const kpis = [
      ["pc-bridge tools", DATA.pcBridgeToolsCount, `pc-gw.${{DATA.domainZone}} · 403 write-gated`, "ok"],
      ["Public Domain", DATA.domainZone, `${{DATA.publicHostsCount}} hosts (pp.ua + Cloudflare)`, "ok"],
      ["systemd timers", st.systemd.active_timers, `failed_units: ${{failedCount}}`, failedCount === 0 ? "ok" : "err"],
      ["Memory MCP", memValue, `${{memSub}} · memory-mcp.${{DATA.domainZone}}`, mem && mem.reachable ? "ok" : "warn"]
    ];
    for (const [label, value, sub, tone] of kpis) {{
      const card = el("div", "card kpi-card");
      const val = el("div", "kpi-v", value);
      if (tone === "err") val.style.color = "var(--err)";
      else if (tone === "warn") val.style.color = "var(--warn)";
      card.append(el("div", "mono", label), val, el("div", "mono", sub));
      kpisRoot.append(card);
    }}

    const ZONES = [
      {{ id: "clients", label: "1. Authenticated Remote Clients", x: 16, y: 16, w: 928, h: 112 }},
      {{ id: "edge", label: `2. Cloudflare Edge & DNS (${{DATA.domainZone}} — free pp.ua, ${{DATA.publicHostsCount}} hosts)`, x: 16, y: 142, w: 928, h: 112 }},
      {{ id: "local_hub", label: "3. Kubuntu Local Tier 1 Services", x: 16, y: 268, w: 928, h: 132 }},
      {{ id: "stores", label: "4. Tier 1 State & Memory Stores", x: 16, y: 414, w: 928, h: 130 }}
    ];

    const NODES = [
      {{ id: "gemini", zone: "clients", x: 36, y: 48, w: 288, h: 66, title: "Gemini Task", sub: "Native Pc Bridge MCP / HTTPS Bearer", tone: "ok", detail: `Allowed tools: ${{DATA.pcBridgeToolsCount}} via pc-gw.${{DATA.domainZone}}` }},
      {{ id: "muse", zone: "clients", x: 336, y: 48, w: 288, h: 66, title: "Muse Cloud VM", sub: "Pc Gw (hub.* RO allowlist)", tone: "ok", detail: `Read-only hub.* via pc-gw.${{DATA.domainZone}} & HA via muse-relay.${{DATA.domainZone}}` }},
      {{ id: "browser", zone: "clients", x: 636, y: 48, w: 288, h: 66, title: "Mobile / Desktop Browser", sub: "Galaxy S26 Ultra (5G/Wi-Fi + AdGuard)", tone: "ok", detail: `Passkey login via id.${{DATA.domainZone}} to app / code / ha.${{DATA.domainZone}}` }},
      {{ id: "pc_gw", zone: "edge", x: 36, y: 174, w: 430, h: 66, title: `pc-bridge-gw (pc-gw.${{DATA.domainZone}})`, sub: `ALLOWED_TOOLS: ${{DATA.pcBridgeToolsCount}} · OAuth 2.1 / ES256 M2M`, tone: "ok", detail: "Fail-closed token auth & allowlist enforcement at Cloudflare Edge; hub.log_event / hub.memory_upsert 403-gated" }},
      {{ id: "passkey_gw", zone: "edge", x: 494, y: 174, w: 430, h: 66, title: `passkey-gateway (app / code / id / ha .${{DATA.domainZone}})`, sub: "Pocket ID Passkey + /arch/tier0/ & /arch/tier1/", tone: "ok", detail: `Cloudflare Tunnel -> Caddy + oauth2-proxy serving DSH, OpenCode, HA, and architecture viewers on ${{DATA.domainZone}}` }},
      {{ id: "pc_mcp", zone: "local_hub", x: 36, y: 304, w: 220, h: 80, title: "pc-bridge-mcp", sub: `pc-bridge.${{DATA.domainZone}}`, tone: "ok", detail: "Local systemd MCP server (127.0.0.1:8088, PC_BRIDGE_ALLOW_ACTIONS=true, max 2 async DSH jobs)" }},
      {{ id: "dsh_hl", zone: "local_hub", x: 274, y: 304, w: 210, h: 80, title: "dsh headless", sub: "muse-ember-1.1-free (max)", tone: "ok", detail: "Headless execution profile under Lean 4 policy-guard" }},
      {{ id: "systemd", zone: "local_hub", x: 502, y: 304, w: 205, h: 80, title: "systemd --user", sub: `timers: ${{st.systemd.active_timers}} / failed: ${{failedCount}}`, tone: failedCount === 0 ? "ok" : "err", detail: failedCount === 0 ? "All user units healthy" : `Failed: ${{st.systemd.failed_units.join(", ")}}` }},
      {{ id: "phone", zone: "local_hub", x: 725, y: 304, w: 199, h: 80, title: "Galaxy S26 Ultra", sub: "Wireless ADB + HA", tone: "ok", detail: `phone.status / phone.notify / phone.list_files via LAN & ha-app.${{DATA.domainZone}}` }},
      {{ id: "agent_hub", zone: "stores", x: 36, y: 450, w: 420, h: 78, title: "<owner>/agent-hub (Private)", sub: `state/current.json (${{st.generated_at}})`, tone: "ok", detail: `Tracked repos: ${{st.repos.length}} · harnesses: ${{st.harnesses.length}} · served at app.${{DATA.domainZone}}/arch/tier1/` }},
      {{ id: "memory_mcp", zone: "stores", x: 504, y: 450, w: 420, h: 78, title: `Memory MCP (memory-mcp.${{DATA.domainZone}})`, sub: `${{memValue}} (${{memSub}})`, tone: mem && mem.reachable ? "ok" : "warn", detail: `last_updated: ${{memUpdated}} · Gemini App via memory-gw.${{DATA.domainZone}}` }}
    ];

    const EDGES = [
      {{ from: "gemini", to: "pc_gw", label: `${{DATA.pcBridgeToolsCount}} tools` }},
      {{ from: "muse", to: "pc_gw", label: "hub.get_state / memory_search" }},
      {{ from: "browser", to: "passkey_gw", label: `HTTPS + Passkey (${{DATA.domainZone}})` }},
      {{ from: "pc_gw", to: "pc_mcp", label: `Tunnel (pc-bridge.${{DATA.domainZone}})` }},
      {{ from: "passkey_gw", to: "agent_hub", label: "/arch/tier1/ (:ro)" }},
      {{ from: "pc_mcp", to: "dsh_hl", label: "pc.dsh_run_*" }},
      {{ from: "pc_mcp", to: "systemd", label: "pc.system_status" }},
      {{ from: "pc_mcp", to: "phone", label: "phone.*" }},
      {{ from: "pc_mcp", to: "agent_hub", label: "hub.* (RO)" }},
      {{ from: "systemd", to: "agent_hub", label: "hub-collect 05:10" }},
      {{ from: "agent_hub", to: "memory_mcp", label: "freshness probe" }}
    ];

    const nodeMap = Object.fromEntries(NODES.map(n => [n.id, n]));
    let selectedId = null;

    function toneColor(tone) {{
      if (tone === "err") return "var(--err)";
      if (tone === "warn") return "var(--warn)";
      return "var(--ok)";
    }}

    function selectNode(id, scrollInspector) {{
      selectedId = selectedId === id ? null : id;
      renderSvg();
      renderNodeList();
      renderInspector();
      if (scrollInspector && selectedId && window.innerWidth <= 920) {{
        document.getElementById("inspector").scrollIntoView({{ behavior: "smooth", block: "nearest" }});
      }}
    }}

    function renderSvg() {{
      const svg = document.getElementById("tier1Svg");
      svg.replaceChildren();
      const outSet = new Set();
      const inSet = new Set();
      if (selectedId) {{
        for (const e of EDGES) {{
          if (e.from === selectedId) outSet.add(e.to);
          if (e.to === selectedId) inSet.add(e.from);
        }}
      }}

      for (const z of ZONES) {{
        svg.append(
          svgEl("rect", {{ class: "zone", x: z.x, y: z.y, width: z.w, height: z.h }}),
          svgEl("text", {{ class: "zone-title", x: z.x + 14, y: z.y + 20 }}, z.label)
        );
      }}

      for (const e of EDGES) {{
        const a = nodeMap[e.from];
        const b = nodeMap[e.to];
        const same = a.zone === b.zone;
        const x1 = same ? (b.x > a.x ? a.x + a.w : a.x) : a.x + a.w / 2;
        const y1 = same ? a.y + a.h / 2 : (b.y > a.y ? a.y + a.h : a.y);
        const x2 = same ? (b.x > a.x ? b.x : b.x + b.w) : b.x + b.w / 2;
        const y2 = same ? b.y + b.h / 2 : (b.y > a.y ? b.y : b.y + b.h);
        const d = same
          ? `M${{x1}} ${{y1}} C${{(x1 + x2) / 2}} ${{y1}},${{(x1 + x2) / 2}} ${{y2}},${{x2}} ${{y2}}`
          : `M${{x1}} ${{y1}} C${{x1}} ${{(y1 + y2) / 2}},${{x2}} ${{(y1 + y2) / 2}},${{x2}} ${{y2}}`;
        const cls = !selectedId ? "edge" : e.from === selectedId ? "edge out" : e.to === selectedId ? "edge in" : "edge dim";
        const path = svgEl("path", {{ class: cls, d }});
        path.append(svgEl("title", null, `${{a.title}} -> ${{b.title}}: ${{e.label}}`));
        svg.append(path);
      }}

      for (const n of NODES) {{
        const cls = !selectedId
          ? "node"
          : n.id === selectedId
            ? "node sel"
            : (outSet.has(n.id) || inSet.has(n.id))
              ? "node"
              : "node dim";
        const g = svgEl("g", {{ class: cls, "data-id": n.id, transform: `translate(${{n.x}},${{n.y}})` }});
        g.append(
          svgEl("rect", {{ class: "box", width: n.w, height: n.h }}),
          svgEl("rect", {{ x: 0, y: 10, width: 4, height: n.h - 20, rx: 2, fill: toneColor(n.tone) }}),
          svgEl("text", {{ class: "t", x: 14, y: 27 }}, n.title),
          svgEl("text", {{ class: "s", x: 14, y: 48 }}, n.sub)
        );
        g.addEventListener("click", (ev) => {{
          ev.stopPropagation();
          selectNode(n.id, true);
        }});
        svg.append(g);
      }}
    }}

    function renderNodeList() {{
      const root = document.getElementById("nodeListView");
      root.replaceChildren();
      for (const z of ZONES) {{
        const block = el("div", "zone-block");
        block.append(el("h3", "", z.label));
        const grid = el("div", "node-list");
        for (const n of NODES.filter(x => x.zone === z.id)) {{
          const btn = el("button", n.id === selectedId ? "node-btn sel" : "node-btn");
          btn.type = "button";
          btn.append(el("strong", "", n.title), el("span", "mono", n.sub));
          btn.addEventListener("click", () => selectNode(n.id, true));
          grid.append(btn);
        }}
        block.append(grid);
        root.append(block);
      }}
    }}

    function renderInspector() {{
      const root = document.getElementById("inspector");
      root.replaceChildren();
      const n = NODES.find(x => x.id === selectedId);
      if (!n) {{
        root.append(
          el("h2", "", "Node Inspector"),
          el("p", "hint", "図またはリストのノードをタップすると、稼働状況と入出力ルートを表示します。")
        );
        return;
      }}

      const hdr = el("div", "sec-hdr");
      hdr.append(el("span", `badge ${{n.tone}}`, n.zone));
      const clearBtn = el("button", "ghost", "Clear");
      clearBtn.type = "button";
      clearBtn.addEventListener("click", () => selectNode(n.id, false));
      hdr.append(clearBtn);
      root.append(hdr, el("h2", "", n.title));

      const detail = el("p", "hint", n.detail);
      detail.style.marginBottom = "8px";
      root.append(detail);

      const kv = el("div", "kv");
      kv.append(el("span", "mono", "Status"), el("span", "mono", n.sub));
      root.append(kv);

      const outEdges = EDGES.filter(e => e.from === n.id);
      const inEdges = EDGES.filter(e => e.to === n.id);

      if (outEdges.length > 0) {{
        const lbl = el("div", "mono", `Outgoing (${{outEdges.length}})`);
        lbl.style.marginTop = "12px";
        root.append(lbl);
        const list = el("div", "conn-list");
        for (const e of outEdges) {{
          const target = nodeMap[e.to];
          const btn = el("button", "conn-btn");
          btn.type = "button";
          btn.append(el("span", "", `→ ${{target.title}}`), el("span", "mono", e.label));
          btn.addEventListener("click", () => selectNode(target.id, false));
          list.append(btn);
        }}
        root.append(list);
      }}

      if (inEdges.length > 0) {{
        const lbl = el("div", "mono", `Incoming (${{inEdges.length}})`);
        lbl.style.marginTop = "12px";
        root.append(lbl);
        const list = el("div", "conn-list");
        for (const e of inEdges) {{
          const src = nodeMap[e.from];
          const btn = el("button", "conn-btn");
          btn.type = "button";
          btn.append(el("span", "", `← ${{src.title}}`), el("span", "mono", e.label));
          btn.addEventListener("click", () => selectNode(src.id, false));
          list.append(btn);
        }}
        root.append(list);
      }}
    }}

    // Zoom & Pan controller (mouse drag, touch drag, 2-finger pinch, Ctrl+wheel)
    const canvasWrap = document.getElementById("canvasWrap");
    const canvasStage = document.getElementById("canvasStage");
    const zoomResetBtn = document.getElementById("zoomResetBtn");
    let scale = 1, panX = 0, panY = 0;
    const pointers = new Map();
    let dragOrigin = null, pinchStart = null;

    function applyTransform() {{
      canvasStage.style.transform = `translate(${{panX}}px, ${{panY}}px) scale(${{scale}})`;
      zoomResetBtn.textContent = `${{Math.round(scale * 100)}}%`;
    }}
    function setZoom(next, cx, cy) {{
      const clamped = Math.min(3.5, Math.max(0.6, next));
      if (cx !== undefined && cy !== undefined) {{
        const ratio = clamped / scale;
        panX = cx - (cx - panX) * ratio;
        panY = cy - (cy - panY) * ratio;
      }}
      scale = clamped;
      applyTransform();
    }}
    function resetView() {{ scale = 1; panX = 0; panY = 0; applyTransform(); }}

    document.getElementById("zoomInBtn").addEventListener("click", () => setZoom(scale * 1.25));
    document.getElementById("zoomOutBtn").addEventListener("click", () => setZoom(scale / 1.25));
    document.getElementById("zoomFitBtn").addEventListener("click", resetView);
    zoomResetBtn.addEventListener("click", resetView);

    canvasWrap.addEventListener("wheel", (ev) => {{
      if (!ev.ctrlKey && !ev.metaKey) return;
      ev.preventDefault();
      const rect = canvasWrap.getBoundingClientRect();
      setZoom(ev.deltaY < 0 ? scale * 1.15 : scale / 1.15, ev.clientX - rect.left, ev.clientY - rect.top);
    }}, {{ passive: false }});

    canvasWrap.addEventListener("pointerdown", (ev) => {{
      if (ev.target.closest(".node")) return;
      canvasWrap.setPointerCapture(ev.pointerId);
      pointers.set(ev.pointerId, {{ x: ev.clientX, y: ev.clientY }});
      if (pointers.size === 1) {{
        dragOrigin = {{ x: ev.clientX - panX, y: ev.clientY - panY }};
      }} else if (pointers.size === 2) {{
        const [p1, p2] = [...pointers.values()];
        pinchStart = {{
          dist: Math.hypot(p2.x - p1.x, p2.y - p1.y) || 1,
          scale,
          cx: (p1.x + p2.x) / 2,
          cy: (p1.y + p2.y) / 2
        }};
        dragOrigin = null;
      }}
    }});
    canvasWrap.addEventListener("pointermove", (ev) => {{
      if (!pointers.has(ev.pointerId)) return;
      pointers.set(ev.pointerId, {{ x: ev.clientX, y: ev.clientY }});
      if (pointers.size === 1 && dragOrigin) {{
        panX = ev.clientX - dragOrigin.x;
        panY = ev.clientY - dragOrigin.y;
        applyTransform();
      }} else if (pointers.size === 2 && pinchStart) {{
        const [p1, p2] = [...pointers.values()];
        const dist = Math.hypot(p2.x - p1.x, p2.y - p1.y) || 1;
        const rect = canvasWrap.getBoundingClientRect();
        setZoom(pinchStart.scale * (dist / pinchStart.dist), pinchStart.cx - rect.left, pinchStart.cy - rect.top);
      }}
    }});
    function endPointer(ev) {{
      pointers.delete(ev.pointerId);
      if (pointers.size < 2) pinchStart = null;
      if (pointers.size === 0) dragOrigin = null;
    }}
    canvasWrap.addEventListener("pointerup", endPointer);
    canvasWrap.addEventListener("pointercancel", endPointer);

    // Diagram / List toggle
    const modeDiagramBtn = document.getElementById("modeDiagramBtn");
    const modeListBtn = document.getElementById("modeListBtn");
    const zoomControls = document.getElementById("zoomControls");
    const nodeListView = document.getElementById("nodeListView");
    const canvasHint = document.getElementById("canvasHint");
    function setDiagramMode(isDiagram) {{
      modeDiagramBtn.classList.toggle("active", isDiagram);
      modeListBtn.classList.toggle("active", !isDiagram);
      canvasWrap.style.display = isDiagram ? "block" : "none";
      zoomControls.style.display = isDiagram ? "flex" : "none";
      canvasHint.style.display = isDiagram ? "block" : "none";
      nodeListView.classList.toggle("active", !isDiagram);
    }}
    modeDiagramBtn.addEventListener("click", () => setDiagramMode(true));
    modeListBtn.addEventListener("click", () => setDiagramMode(false));

    // Domains filtering
    let hostCat = "all";
    let hostQuery = "";
    function renderHosts() {{
      const body = document.getElementById("hostsBody");
      body.replaceChildren();
      const q = hostQuery.trim().toLowerCase();
      const rows = DATA.publicHosts.filter(h => {{
        const catOk = hostCat === "all" || h.category === hostCat;
        const qOk = !q
          || h.host.toLowerCase().includes(q)
          || h.route.toLowerCase().includes(q)
          || h.auth.toLowerCase().includes(q)
          || h.target.toLowerCase().includes(q);
        return catOk && qOk;
      }});
      document.getElementById("hostsCountLabel").textContent = `${{rows.length}} / ${{DATA.publicHostsCount}} shown`;
      for (const h of rows) {{
        const tr = document.createElement("tr");
        const tdHost = el("td", "mono", h.host);
        tdHost.setAttribute("data-label", "Host");
        const tdCat = el("td", "");
        tdCat.setAttribute("data-label", "Cat");
        tdCat.append(el("span", "badge", h.category));
        const tdRoute = el("td", "mono", h.route);
        tdRoute.setAttribute("data-label", "Route");
        const tdAuth = el("td", "mono", h.auth);
        tdAuth.setAttribute("data-label", "Auth");
        const tdTarget = el("td", "desc-cell", h.target);
        tdTarget.setAttribute("data-label", "Target");
        tr.append(tdHost, tdCat, tdRoute, tdAuth, tdTarget);
        body.append(tr);
      }}
    }}
    document.querySelectorAll("#hostCatPills button").forEach(btn => btn.addEventListener("click", () => {{
      hostCat = btn.getAttribute("data-host-cat");
      document.querySelectorAll("#hostCatPills button").forEach(x => x.classList.toggle("active", x === btn));
      renderHosts();
    }}));
    document.getElementById("hostSearch").addEventListener("input", (ev) => {{
      hostQuery = ev.target.value;
      renderHosts();
    }});

    // Tools filtering
    let cat = "all";
    let toolQuery = "";
    function renderTools() {{
      const body = document.getElementById("toolsBody");
      body.replaceChildren();
      const q = toolQuery.trim().toLowerCase();
      const rows = DATA.pcBridgeTools.filter(t => {{
        const catOk = cat === "all" || t.category === cat;
        const qOk = !q || t.name.toLowerCase().includes(q) || t.description.toLowerCase().includes(q);
        return catOk && qOk;
      }});
      document.getElementById("toolsCountLabel").textContent = `${{rows.length}} / ${{DATA.pcBridgeToolsCount}} shown`;
      for (const tool of rows) {{
        const tr = document.createElement("tr");
        const tdName = el("td", "mono", tool.name);
        tdName.setAttribute("data-label", "Tool");
        const tdCat = el("td", "mono", tool.category);
        tdCat.setAttribute("data-label", "Cat");
        const tdDesc = el("td", "desc-cell", tool.description);
        tdDesc.setAttribute("data-label", "Description");
        tr.append(tdName, tdCat, tdDesc);
        body.append(tr);
      }}
    }}
    document.querySelectorAll("#catPills button").forEach(btn => btn.addEventListener("click", () => {{
      cat = btn.getAttribute("data-cat");
      document.querySelectorAll("#catPills button").forEach(x => x.classList.toggle("active", x === btn));
      renderTools();
    }}));
    document.getElementById("toolSearch").addEventListener("input", (ev) => {{
      toolQuery = ev.target.value;
      renderTools();
    }});

    const gatedBody = document.getElementById("gatedBody");
    for (const g of DATA.gatedTools) {{
      const tr = document.createElement("tr");
      const tdName = el("td", "mono", g.name);
      tdName.setAttribute("data-label", "Tool");
      const tdStatus = el("td", "");
      tdStatus.setAttribute("data-label", "Status");
      tdStatus.append(el("span", "badge err", g.status));
      const tdReason = el("td", "desc-cell", g.reason);
      tdReason.setAttribute("data-label", "Reason");
      tr.append(tdName, tdStatus, tdReason);
      gatedBody.append(tr);
    }}

    // Harnesses & Repos
    const harnessesBody = document.getElementById("harnessesBody");
    for (const h of st.harnesses) {{
      const tr = document.createElement("tr");
      const tdName = el("td", "mono", h.name);
      tdName.setAttribute("data-label", "Harness");
      const tdUnit = el("td", "");
      tdUnit.setAttribute("data-label", "Unit");
      const unitState = h.unit_active ?? "n/a";
      tdUnit.append(el("span", unitState === "active" ? "badge ok" : "badge", unitState));
      const tdVer = el("td", "mono", h.version ?? "n/a");
      tdVer.setAttribute("data-label", "Version");
      const tdData = el("td", "mono", `${{h.data_files}} files · ${{fmtBytes(h.data_bytes)}}`);
      tdData.setAttribute("data-label", "Data");
      tr.append(tdName, tdUnit, tdVer, tdData);
      harnessesBody.append(tr);
    }}

    const reposBody = document.getElementById("reposBody");
    for (const repo of st.repos) {{
      const tr = document.createElement("tr");
      const tdName = el("td", "mono", repo.name);
      tdName.setAttribute("data-label", "Repo");
      const tdBr = el("td", "mono", repo.branch);
      tdBr.setAttribute("data-label", "Branch");
      const tdHead = el("td", "mono", repo.head);
      tdHead.setAttribute("data-label", "HEAD");
      const tdDirty = el("td", "");
      tdDirty.setAttribute("data-label", "Dirty");
      tdDirty.append(el("span", repo.dirty > 0 ? "badge warn" : "badge ok", String(repo.dirty)));
      tr.append(tdName, tdBr, tdHead, tdDirty);
      reposBody.append(tr);
    }}

    // Raw D2 / JSON + Copy buttons
    const jsonText = JSON.stringify(DATA, null, 2);
    document.getElementById("d2Pre").textContent = D2_SRC;
    document.getElementById("jsonPre").textContent = jsonText;
    function bindCopy(btnId, text) {{
      const btn = document.getElementById(btnId);
      const orig = btn.textContent;
      btn.addEventListener("click", async () => {{
        try {{
          await navigator.clipboard.writeText(text);
          btn.textContent = "Copied!";
          setTimeout(() => {{ btn.textContent = orig; }}, 1500);
        }} catch (_) {{
          btn.textContent = "Select text";
          setTimeout(() => {{ btn.textContent = orig; }}, 1500);
        }}
      }});
    }}
    bindCopy("copyD2Btn", D2_SRC);
    bindCopy("copyJsonBtn", jsonText);

    // Top tabs & Theme toggle
    document.querySelectorAll("[data-tab]").forEach(btn => btn.addEventListener("click", () => {{
      const t = btn.getAttribute("data-tab");
      document.querySelectorAll("[data-tab]").forEach(b => b.classList.toggle("active", b === btn));
      document.querySelectorAll(".panel").forEach(p => p.classList.toggle("active", p.id === `tab-${{t}}`));
    }}));
    document.getElementById("themeBtn").addEventListener("click", () => {{
      const next = document.documentElement.getAttribute("data-theme") === "dark" ? "light" : "dark";
      document.documentElement.setAttribute("data-theme", next);
      document.getElementById("themeBtn").textContent = next === "dark" ? "Light" : "Dark";
    }});

    renderSvg();
    renderNodeList();
    renderInspector();
    renderHosts();
    renderTools();
  </script>
</body>
</html>
"##
    ))
}

#[cfg(test)]
mod tests {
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
        assert!(
            a["tier1-hub.d2"].contains(&format!("ALLOWED_TOOLS: {} tools", PC_BRIDGE_TOOLS.len()))
        );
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
}
