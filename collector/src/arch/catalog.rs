use serde::Serialize;

use super::ArchSnapshot;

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
        "DSH Web UI, /jobs, /term, and /arch/tier0/, /arch/tier1/ viewers",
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
    (
        "term.example.invalid",
        "web",
        "Cloudflare Tunnel -> Caddy + oauth2-proxy",
        "Passkey (Pocket ID)",
        "Standalone Terminal PWA (/term -> ttyd 127.0.0.1:7681)",
    ),
];

pub const PC_BRIDGE_TOOLS: &[(&str, &str, &str)] = &[
    (
        "hub.claim_acquire",
        "hub",
        "Atomically acquire or re-enter a TTL lease for a task, PR, or review",
    ),
    (
        "hub.claim_list",
        "hub",
        "List active cross-harness leases and recent completed idempotency records (RO)",
    ),
    (
        "hub.claim_release",
        "hub",
        "Release an active lease and record completion or aborted tombstone",
    ),
    (
        "hub.claim_renew",
        "hub",
        "Extend the TTL of an active lease held by the same holder",
    ),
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
        "pc.agy_run_cancel",
        "pc",
        "Cancel a running async local agy -p job by job_id",
    ),
    (
        "pc.agy_run_start",
        "pc",
        "Start async single-shot local agy -p job (gated by allow_agy_auto, default max 10 concurrent)",
    ),
    (
        "pc.agy_run_status",
        "pc",
        "Poll async agy -p job status/output or list recent jobs",
    ),
    (
        "pc.dsbot_run_cancel",
        "pc",
        "Cancel a running DS Bot Local API run by run_id",
    ),
    (
        "pc.dsbot_run_start",
        "pc",
        "Delegate task/message to allowlisted DS Bot target via loopback Local API (vault-keeper forbidden)",
    ),
    (
        "pc.dsbot_run_status",
        "pc",
        "Check status of a DS Bot Local API run by run_id or list recent runs",
    ),
    (
        "pc.dsh_ask",
        "dsh",
        "Synchronous read-only local DSH headless query (90s cap)",
    ),
    (
        "pc.dsh_models",
        "dsh",
        "List allowed OpenCode Go DSH models, pricing, and quota cooldown health (RO)",
    ),
    (
        "pc.dsh_run_cancel",
        "dsh",
        "Cancel a running async local DSH headless job by job_id",
    ),
    (
        "pc.dsh_run_start",
        "dsh",
        "Start async local DSH headless job (default max 10 concurrent, configurable timeout)",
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
        "pc.quota_status",
        "pc",
        "Return unified read-only quota status (cached agy usage and dsh_models health)",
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
        "pc.trigger_sync_unit",
        "pc",
        "Trigger an allowlisted systemd --user .service unit with --no-block and cooldown",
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

pub(super) fn build_tier1_json(snapshot: &ArchSnapshot) -> Result<String, String> {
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
            GatedToolSpec {
                name: "pc.atomic_install_binary",
                status: "403-gated",
                reason: "Local origin only; omitted from pc-bridge-gw ALLOWED_TOOLS",
            },
            GatedToolSpec {
                name: "pc.run_readonly_cmd",
                status: "403-gated",
                reason: "Local origin only; omitted from pc-bridge-gw ALLOWED_TOOLS",
            },
            GatedToolSpec {
                name: "phone.open_url",
                status: "403-gated",
                reason: "Local origin only; omitted from pc-bridge-gw ALLOWED_TOOLS",
            },
        ],
    };
    let mut rendered = serde_json::to_string_pretty(&doc)
        .map_err(|error| format!("serialize tier1 architecture json: {error}"))?;
    rendered.push('\n');
    Ok(rendered)
}
