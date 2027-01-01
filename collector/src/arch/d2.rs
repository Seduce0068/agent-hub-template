use super::catalog::{PC_BRIDGE_TOOLS, PUBLIC_HOSTS};
use super::ArchSnapshot;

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

pub(super) fn build_tier1_d2(snapshot: &ArchSnapshot) -> String {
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
  passkey_gw: "passkey-gateway (Caddy + Pocket ID)\napp / code / id / ha / search / term .example.invalid\n/jobs, /term, /arch/tier0/ & /arch/tier1/" {{ shape: hexagon }}
}}

local_hub: "Kubuntu Local Tier 1 Services" {{
  pc_mcp: "pc-bridge-mcp.service\npc-bridge.example.invalid -> 127.0.0.1:8088\nPC_BRIDGE_ALLOW_ACTIONS=true" {{ style.border-radius: 10 }}
  dsh_hl: "dsh --profile headless\nopencode-go/deepseek-v4.1-flash" {{ style.border-radius: 10 }}
  systemd: "systemd --user\nactive_timers: {timers} / failed: {failed}" {{ style.border-radius: 10 }}
  phone: "Galaxy S26 Ultra\nWireless ADB (LAN) + HA" {{ style.border-radius: 10 }}
}}

stores: "Tier 1 State, Config & Memory Stores" {{
  agent_hub: "<owner>/agent-hub (Private)\nstate/current.json ({gen_at})" {{ style.border-radius: 10 }}
  home_config: "Seduce0068/home-config (Private)\nsystemd / auto-update / agent-pull\ntemplate: linux-auto-update-template" {{ style.border-radius: 10 }}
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
stores.home_config -> local_hub.systemd: "sync.rs / auto-update"
stores.agent_hub -> stores.memory_mcp: "freshness probe"
"#
    )
}
