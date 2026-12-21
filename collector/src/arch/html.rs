use super::catalog::{PC_BRIDGE_TOOLS, PUBLIC_HOSTS};
use super::html_script::SCRIPT_BODY;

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

pub(super) fn build_tier1_html(tier1_json: &str, d2_src: &str) -> Result<String, String> {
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
{SCRIPT_BODY}  </script>
</body>
</html>
"##
    ))
}
