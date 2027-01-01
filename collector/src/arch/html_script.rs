pub(super) const SCRIPT_BODY: &str = r##"    const SVG_NS = "http://www.w3.org/2000/svg";
    const st = DATA.stateSnapshot;
    const mem = st.memory_mcp ?? null;
    const memUpdated = mem ? (mem.last_updated ?? "unknown") : "n/a";
    const memValue = mem ? (mem.reachable ? `${mem.entities} / ${mem.relations}` : "unreachable") : "n/a";
    const memSub = mem ? `reachable: ${mem.reachable}` : "not collected";
    const failedCount = st.systemd.failed_units.length;

    function el(tag, className, text) {
      const node = document.createElement(tag);
      if (className) node.className = className;
      if (text !== undefined && text !== null) node.textContent = String(text);
      return node;
    }

    function svgEl(tag, attrs, text) {
      const node = document.createElementNS(SVG_NS, tag);
      if (attrs) {
        for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, String(v));
      }
      if (text !== undefined && text !== null) node.textContent = String(text);
      return node;
    }

    function fmtBytes(bytes) {
      if (typeof bytes !== "number" || !Number.isFinite(bytes)) return "n/a";
      if (bytes >= 1073741824) return `${(bytes / 1073741824).toFixed(2)} GB`;
      if (bytes >= 1048576) return `${(bytes / 1048576).toFixed(1)} MB`;
      if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
      return `${bytes} B`;
    }

    document.getElementById("hdrMeta").textContent = `zone=${DATA.domainZone} (${DATA.publicHostsCount} hosts) · generated=${st.generated_at} · memory=${memUpdated}`;

    const kpisRoot = document.getElementById("kpis");
    const kpis = [
      ["pc-bridge tools", DATA.pcBridgeToolsCount, `pc-gw.${DATA.domainZone} · 403 write-gated`, "ok"],
      ["Public Domain", DATA.domainZone, `${DATA.publicHostsCount} hosts (pp.ua + Cloudflare)`, "ok"],
      ["systemd timers", st.systemd.active_timers, `failed_units: ${failedCount}`, failedCount === 0 ? "ok" : "err"],
      ["Memory MCP", memValue, `${memSub} · memory-mcp.${DATA.domainZone}`, mem && mem.reachable ? "ok" : "warn"]
    ];
    for (const [label, value, sub, tone] of kpis) {
      const card = el("div", "card kpi-card");
      const val = el("div", "kpi-v", value);
      if (tone === "err") val.style.color = "var(--err)";
      else if (tone === "warn") val.style.color = "var(--warn)";
      card.append(el("div", "mono", label), val, el("div", "mono", sub));
      kpisRoot.append(card);
    }

    const ZONES = [
      { id: "clients", label: "1. Authenticated Remote Clients", x: 16, y: 16, w: 928, h: 112 },
      { id: "edge", label: `2. Cloudflare Edge & DNS (${DATA.domainZone} — free pp.ua, ${DATA.publicHostsCount} hosts)`, x: 16, y: 142, w: 928, h: 112 },
      { id: "local_hub", label: "3. Kubuntu Local Tier 1 Services", x: 16, y: 268, w: 928, h: 132 },
      { id: "stores", label: "4. Tier 1 State, Config & Memory Stores", x: 16, y: 414, w: 928, h: 130 }
    ];

    const NODES = [
      { id: "gemini", zone: "clients", x: 36, y: 48, w: 288, h: 66, title: "Gemini Task", sub: "Native Pc Bridge MCP / HTTPS Bearer", tone: "ok", detail: `Allowed tools: ${DATA.pcBridgeToolsCount} via pc-gw.${DATA.domainZone}` },
      { id: "muse", zone: "clients", x: 336, y: 48, w: 288, h: 66, title: "Muse Cloud VM", sub: "Pc Gw (hub.* RO allowlist)", tone: "ok", detail: `Read-only hub.* via pc-gw.${DATA.domainZone} & HA via muse-relay.${DATA.domainZone}` },
      { id: "browser", zone: "clients", x: 636, y: 48, w: 288, h: 66, title: "Mobile / Desktop Browser", sub: "Galaxy S26 Ultra (5G/Wi-Fi + AdGuard)", tone: "ok", detail: `Passkey login via id.${DATA.domainZone} to app / code / ha.${DATA.domainZone}` },
      { id: "pc_gw", zone: "edge", x: 36, y: 174, w: 430, h: 66, title: `pc-bridge-gw (pc-gw.${DATA.domainZone})`, sub: `ALLOWED_TOOLS: ${DATA.pcBridgeToolsCount} · OAuth 2.1 / ES256 M2M`, tone: "ok", detail: "Fail-closed token auth & allowlist enforcement at Cloudflare Edge; hub.log_event / hub.memory_upsert 403-gated" },
      { id: "passkey_gw", zone: "edge", x: 494, y: 174, w: 430, h: 66, title: `passkey-gateway (app / code / id / ha / term .${DATA.domainZone})`, sub: "Pocket ID Passkey + /jobs, /term, /arch/tier0..1/", tone: "ok", detail: `Cloudflare Tunnel -> Caddy + oauth2-proxy serving DSH (/jobs, /term, /arch/tier0..1/), OpenCode, HA, Search, and standalone Terminal PWA on ${DATA.domainZone}` },
      { id: "pc_mcp", zone: "local_hub", x: 36, y: 304, w: 220, h: 80, title: "pc-bridge-mcp", sub: `pc-bridge.${DATA.domainZone}`, tone: "ok", detail: "Local systemd MCP server (127.0.0.1:8088, PC_BRIDGE_ALLOW_ACTIONS=true, default max 10 concurrent DSH/agy jobs)" },
      { id: "dsh_hl", zone: "local_hub", x: 274, y: 304, w: 210, h: 80, title: "dsh headless", sub: "opencode-go/deepseek-v4.1-flash", tone: "ok", detail: "Headless execution profile under Lean 4 policy-guard" },
      { id: "systemd", zone: "local_hub", x: 502, y: 304, w: 205, h: 80, title: "systemd --user", sub: `timers: ${st.systemd.active_timers} / failed: ${failedCount}`, tone: failedCount === 0 ? "ok" : "err", detail: failedCount === 0 ? "All user units healthy" : `Failed: ${st.systemd.failed_units.join(", ")}` },
      { id: "phone", zone: "local_hub", x: 725, y: 304, w: 199, h: 80, title: "Galaxy S26 Ultra", sub: "Wireless ADB + HA", tone: "ok", detail: `phone.status / phone.notify / phone.list_files via LAN & ha-app.${DATA.domainZone}` },
      { id: "agent_hub", zone: "stores", x: 36, y: 450, w: 288, h: 78, title: "<owner>/agent-hub (Private)", sub: `state/current.json (${st.generated_at})`, tone: "ok", detail: `Tracked repos: ${st.repos.length} · harnesses: ${st.harnesses.length} · served at app.${DATA.domainZone}/arch/tier1/` },
      { id: "home_config", zone: "stores", x: 336, y: 450, w: 288, h: 78, title: "Seduce0068/home-config (Private)", sub: "systemd / auto-update / agent-pull", tone: "ok", detail: "Managed via bin/sync.rs (systemd/user, ~/.local/share/auto-update, agent-pull, dsh/scripts, local-bin) · public template: Seduce0068/linux-auto-update-template" },
      { id: "memory_mcp", zone: "stores", x: 636, y: 450, w: 288, h: 78, title: `Memory MCP (memory-mcp.${DATA.domainZone})`, sub: `${memValue} (${memSub})`, tone: mem && mem.reachable ? "ok" : "warn", detail: `last_updated: ${memUpdated} · Gemini App via memory-gw.${DATA.domainZone}` }
    ];

    const EDGES = [
      { from: "gemini", to: "pc_gw", label: `${DATA.pcBridgeToolsCount} tools` },
      { from: "muse", to: "pc_gw", label: "hub.get_state / memory_search" },
      { from: "browser", to: "passkey_gw", label: `HTTPS + Passkey (${DATA.domainZone})` },
      { from: "pc_gw", to: "pc_mcp", label: `Tunnel (pc-bridge.${DATA.domainZone})` },
      { from: "passkey_gw", to: "agent_hub", label: "/arch/tier1/ (:ro)" },
      { from: "pc_mcp", to: "dsh_hl", label: "pc.dsh_run_*" },
      { from: "pc_mcp", to: "systemd", label: "pc.system_status" },
      { from: "pc_mcp", to: "phone", label: "phone.*" },
      { from: "pc_mcp", to: "agent_hub", label: "hub.* (RO)" },
      { from: "systemd", to: "agent_hub", label: "hub-collect 05:10" },
      { from: "home_config", to: "systemd", label: "sync.rs / auto-update" },
      { from: "agent_hub", to: "memory_mcp", label: "freshness probe" }
    ];

    const nodeMap = Object.fromEntries(NODES.map(n => [n.id, n]));
    let selectedId = null;

    function toneColor(tone) {
      if (tone === "err") return "var(--err)";
      if (tone === "warn") return "var(--warn)";
      return "var(--ok)";
    }

    function selectNode(id, scrollInspector) {
      selectedId = selectedId === id ? null : id;
      renderSvg();
      renderNodeList();
      renderInspector();
      if (scrollInspector && selectedId && window.innerWidth <= 920) {
        document.getElementById("inspector").scrollIntoView({ behavior: "smooth", block: "nearest" });
      }
    }

    function renderSvg() {
      const svg = document.getElementById("tier1Svg");
      svg.replaceChildren();
      const outSet = new Set();
      const inSet = new Set();
      if (selectedId) {
        for (const e of EDGES) {
          if (e.from === selectedId) outSet.add(e.to);
          if (e.to === selectedId) inSet.add(e.from);
        }
      }

      for (const z of ZONES) {
        svg.append(
          svgEl("rect", { class: "zone", x: z.x, y: z.y, width: z.w, height: z.h }),
          svgEl("text", { class: "zone-title", x: z.x + 14, y: z.y + 20 }, z.label)
        );
      }

      for (const e of EDGES) {
        const a = nodeMap[e.from];
        const b = nodeMap[e.to];
        const same = a.zone === b.zone;
        const x1 = same ? (b.x > a.x ? a.x + a.w : a.x) : a.x + a.w / 2;
        const y1 = same ? a.y + a.h / 2 : (b.y > a.y ? a.y + a.h : a.y);
        const x2 = same ? (b.x > a.x ? b.x : b.x + b.w) : b.x + b.w / 2;
        const y2 = same ? b.y + b.h / 2 : (b.y > a.y ? b.y : b.y + b.h);
        const d = same
          ? `M${x1} ${y1} C${(x1 + x2) / 2} ${y1},${(x1 + x2) / 2} ${y2},${x2} ${y2}`
          : `M${x1} ${y1} C${x1} ${(y1 + y2) / 2},${x2} ${(y1 + y2) / 2},${x2} ${y2}`;
        const cls = !selectedId ? "edge" : e.from === selectedId ? "edge out" : e.to === selectedId ? "edge in" : "edge dim";
        const path = svgEl("path", { class: cls, d });
        path.append(svgEl("title", null, `${a.title} -> ${b.title}: ${e.label}`));
        svg.append(path);
      }

      for (const n of NODES) {
        const cls = !selectedId
          ? "node"
          : n.id === selectedId
            ? "node sel"
            : (outSet.has(n.id) || inSet.has(n.id))
              ? "node"
              : "node dim";
        const g = svgEl("g", { class: cls, "data-id": n.id, transform: `translate(${n.x},${n.y})` });
        g.append(
          svgEl("rect", { class: "box", width: n.w, height: n.h }),
          svgEl("rect", { x: 0, y: 10, width: 4, height: n.h - 20, rx: 2, fill: toneColor(n.tone) }),
          svgEl("text", { class: "t", x: 14, y: 27 }, n.title),
          svgEl("text", { class: "s", x: 14, y: 48 }, n.sub)
        );
        g.addEventListener("click", (ev) => {
          ev.stopPropagation();
          selectNode(n.id, true);
        });
        svg.append(g);
      }
    }

    function renderNodeList() {
      const root = document.getElementById("nodeListView");
      root.replaceChildren();
      for (const z of ZONES) {
        const block = el("div", "zone-block");
        block.append(el("h3", "", z.label));
        const grid = el("div", "node-list");
        for (const n of NODES.filter(x => x.zone === z.id)) {
          const btn = el("button", n.id === selectedId ? "node-btn sel" : "node-btn");
          btn.type = "button";
          btn.append(el("strong", "", n.title), el("span", "mono", n.sub));
          btn.addEventListener("click", () => selectNode(n.id, true));
          grid.append(btn);
        }
        block.append(grid);
        root.append(block);
      }
    }

    function renderInspector() {
      const root = document.getElementById("inspector");
      root.replaceChildren();
      const n = NODES.find(x => x.id === selectedId);
      if (!n) {
        root.append(
          el("h2", "", "Node Inspector"),
          el("p", "hint", "図またはリストのノードをタップすると、稼働状況と入出力ルートを表示します。")
        );
        return;
      }

      const hdr = el("div", "sec-hdr");
      hdr.append(el("span", `badge ${n.tone}`, n.zone));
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

      if (outEdges.length > 0) {
        const lbl = el("div", "mono", `Outgoing (${outEdges.length})`);
        lbl.style.marginTop = "12px";
        root.append(lbl);
        const list = el("div", "conn-list");
        for (const e of outEdges) {
          const target = nodeMap[e.to];
          const btn = el("button", "conn-btn");
          btn.type = "button";
          btn.append(el("span", "", `→ ${target.title}`), el("span", "mono", e.label));
          btn.addEventListener("click", () => selectNode(target.id, false));
          list.append(btn);
        }
        root.append(list);
      }

      if (inEdges.length > 0) {
        const lbl = el("div", "mono", `Incoming (${inEdges.length})`);
        lbl.style.marginTop = "12px";
        root.append(lbl);
        const list = el("div", "conn-list");
        for (const e of inEdges) {
          const src = nodeMap[e.from];
          const btn = el("button", "conn-btn");
          btn.type = "button";
          btn.append(el("span", "", `← ${src.title}`), el("span", "mono", e.label));
          btn.addEventListener("click", () => selectNode(src.id, false));
          list.append(btn);
        }
        root.append(list);
      }
    }

    // Zoom & Pan controller (mouse drag, touch drag, 2-finger pinch, Ctrl+wheel)
    const canvasWrap = document.getElementById("canvasWrap");
    const canvasStage = document.getElementById("canvasStage");
    const zoomResetBtn = document.getElementById("zoomResetBtn");
    let scale = 1, panX = 0, panY = 0;
    const pointers = new Map();
    let dragOrigin = null, pinchStart = null;

    function applyTransform() {
      canvasStage.style.transform = `translate(${panX}px, ${panY}px) scale(${scale})`;
      zoomResetBtn.textContent = `${Math.round(scale * 100)}%`;
    }
    function setZoom(next, cx, cy) {
      const clamped = Math.min(3.5, Math.max(0.6, next));
      if (cx !== undefined && cy !== undefined) {
        const ratio = clamped / scale;
        panX = cx - (cx - panX) * ratio;
        panY = cy - (cy - panY) * ratio;
      }
      scale = clamped;
      applyTransform();
    }
    function resetView() { scale = 1; panX = 0; panY = 0; applyTransform(); }

    document.getElementById("zoomInBtn").addEventListener("click", () => setZoom(scale * 1.25));
    document.getElementById("zoomOutBtn").addEventListener("click", () => setZoom(scale / 1.25));
    document.getElementById("zoomFitBtn").addEventListener("click", resetView);
    zoomResetBtn.addEventListener("click", resetView);

    canvasWrap.addEventListener("wheel", (ev) => {
      if (!ev.ctrlKey && !ev.metaKey) return;
      ev.preventDefault();
      const rect = canvasWrap.getBoundingClientRect();
      setZoom(ev.deltaY < 0 ? scale * 1.15 : scale / 1.15, ev.clientX - rect.left, ev.clientY - rect.top);
    }, { passive: false });

    canvasWrap.addEventListener("pointerdown", (ev) => {
      if (ev.target.closest(".node")) return;
      canvasWrap.setPointerCapture(ev.pointerId);
      pointers.set(ev.pointerId, { x: ev.clientX, y: ev.clientY });
      if (pointers.size === 1) {
        dragOrigin = { x: ev.clientX - panX, y: ev.clientY - panY };
      } else if (pointers.size === 2) {
        const [p1, p2] = [...pointers.values()];
        pinchStart = {
          dist: Math.hypot(p2.x - p1.x, p2.y - p1.y) || 1,
          scale,
          cx: (p1.x + p2.x) / 2,
          cy: (p1.y + p2.y) / 2
        };
        dragOrigin = null;
      }
    });
    canvasWrap.addEventListener("pointermove", (ev) => {
      if (!pointers.has(ev.pointerId)) return;
      pointers.set(ev.pointerId, { x: ev.clientX, y: ev.clientY });
      if (pointers.size === 1 && dragOrigin) {
        panX = ev.clientX - dragOrigin.x;
        panY = ev.clientY - dragOrigin.y;
        applyTransform();
      } else if (pointers.size === 2 && pinchStart) {
        const [p1, p2] = [...pointers.values()];
        const dist = Math.hypot(p2.x - p1.x, p2.y - p1.y) || 1;
        const rect = canvasWrap.getBoundingClientRect();
        setZoom(pinchStart.scale * (dist / pinchStart.dist), pinchStart.cx - rect.left, pinchStart.cy - rect.top);
      }
    });
    function endPointer(ev) {
      pointers.delete(ev.pointerId);
      if (pointers.size < 2) pinchStart = null;
      if (pointers.size === 0) dragOrigin = null;
    }
    canvasWrap.addEventListener("pointerup", endPointer);
    canvasWrap.addEventListener("pointercancel", endPointer);

    // Diagram / List toggle
    const modeDiagramBtn = document.getElementById("modeDiagramBtn");
    const modeListBtn = document.getElementById("modeListBtn");
    const zoomControls = document.getElementById("zoomControls");
    const nodeListView = document.getElementById("nodeListView");
    const canvasHint = document.getElementById("canvasHint");
    function setDiagramMode(isDiagram) {
      modeDiagramBtn.classList.toggle("active", isDiagram);
      modeListBtn.classList.toggle("active", !isDiagram);
      canvasWrap.style.display = isDiagram ? "block" : "none";
      zoomControls.style.display = isDiagram ? "flex" : "none";
      canvasHint.style.display = isDiagram ? "block" : "none";
      nodeListView.classList.toggle("active", !isDiagram);
    }
    modeDiagramBtn.addEventListener("click", () => setDiagramMode(true));
    modeListBtn.addEventListener("click", () => setDiagramMode(false));

    // Domains filtering
    let hostCat = "all";
    let hostQuery = "";
    function renderHosts() {
      const body = document.getElementById("hostsBody");
      body.replaceChildren();
      const q = hostQuery.trim().toLowerCase();
      const rows = DATA.publicHosts.filter(h => {
        const catOk = hostCat === "all" || h.category === hostCat;
        const qOk = !q
          || h.host.toLowerCase().includes(q)
          || h.route.toLowerCase().includes(q)
          || h.auth.toLowerCase().includes(q)
          || h.target.toLowerCase().includes(q);
        return catOk && qOk;
      });
      document.getElementById("hostsCountLabel").textContent = `${rows.length} / ${DATA.publicHostsCount} shown`;
      for (const h of rows) {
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
      }
    }
    document.querySelectorAll("#hostCatPills button").forEach(btn => btn.addEventListener("click", () => {
      hostCat = btn.getAttribute("data-host-cat");
      document.querySelectorAll("#hostCatPills button").forEach(x => x.classList.toggle("active", x === btn));
      renderHosts();
    }));
    document.getElementById("hostSearch").addEventListener("input", (ev) => {
      hostQuery = ev.target.value;
      renderHosts();
    });

    // Tools filtering
    let cat = "all";
    let toolQuery = "";
    function renderTools() {
      const body = document.getElementById("toolsBody");
      body.replaceChildren();
      const q = toolQuery.trim().toLowerCase();
      const rows = DATA.pcBridgeTools.filter(t => {
        const catOk = cat === "all" || t.category === cat;
        const qOk = !q || t.name.toLowerCase().includes(q) || t.description.toLowerCase().includes(q);
        return catOk && qOk;
      });
      document.getElementById("toolsCountLabel").textContent = `${rows.length} / ${DATA.pcBridgeToolsCount} shown`;
      for (const tool of rows) {
        const tr = document.createElement("tr");
        const tdName = el("td", "mono", tool.name);
        tdName.setAttribute("data-label", "Tool");
        const tdCat = el("td", "mono", tool.category);
        tdCat.setAttribute("data-label", "Cat");
        const tdDesc = el("td", "desc-cell", tool.description);
        tdDesc.setAttribute("data-label", "Description");
        tr.append(tdName, tdCat, tdDesc);
        body.append(tr);
      }
    }
    document.querySelectorAll("#catPills button").forEach(btn => btn.addEventListener("click", () => {
      cat = btn.getAttribute("data-cat");
      document.querySelectorAll("#catPills button").forEach(x => x.classList.toggle("active", x === btn));
      renderTools();
    }));
    document.getElementById("toolSearch").addEventListener("input", (ev) => {
      toolQuery = ev.target.value;
      renderTools();
    });

    const gatedBody = document.getElementById("gatedBody");
    for (const g of DATA.gatedTools) {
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
    }

    // Harnesses & Repos
    const harnessesBody = document.getElementById("harnessesBody");
    for (const h of st.harnesses) {
      const tr = document.createElement("tr");
      const tdName = el("td", "mono", h.name);
      tdName.setAttribute("data-label", "Harness");
      const tdUnit = el("td", "");
      tdUnit.setAttribute("data-label", "Unit");
      const unitState = h.unit_active ?? "n/a";
      tdUnit.append(el("span", unitState === "active" ? "badge ok" : "badge", unitState));
      const tdVer = el("td", "mono", h.version ?? "n/a");
      tdVer.setAttribute("data-label", "Version");
      const tdData = el("td", "mono", `${h.data_files} files · ${fmtBytes(h.data_bytes)}`);
      tdData.setAttribute("data-label", "Data");
      tr.append(tdName, tdUnit, tdVer, tdData);
      harnessesBody.append(tr);
    }

    const reposBody = document.getElementById("reposBody");
    for (const repo of st.repos) {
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
    }

    // Raw D2 / JSON + Copy buttons
    const jsonText = JSON.stringify(DATA, null, 2);
    document.getElementById("d2Pre").textContent = D2_SRC;
    document.getElementById("jsonPre").textContent = jsonText;
    function bindCopy(btnId, text) {
      const btn = document.getElementById(btnId);
      const orig = btn.textContent;
      btn.addEventListener("click", async () => {
        try {
          await navigator.clipboard.writeText(text);
          btn.textContent = "Copied!";
          setTimeout(() => { btn.textContent = orig; }, 1500);
        } catch (_) {
          btn.textContent = "Select text";
          setTimeout(() => { btn.textContent = orig; }, 1500);
        }
      });
    }
    bindCopy("copyD2Btn", D2_SRC);
    bindCopy("copyJsonBtn", jsonText);

    // Top tabs & Theme toggle
    document.querySelectorAll("[data-tab]").forEach(btn => btn.addEventListener("click", () => {
      const t = btn.getAttribute("data-tab");
      document.querySelectorAll("[data-tab]").forEach(b => b.classList.toggle("active", b === btn));
      document.querySelectorAll(".panel").forEach(p => p.classList.toggle("active", p.id === `tab-${t}`));
    }));
    document.getElementById("themeBtn").addEventListener("click", () => {
      const next = document.documentElement.getAttribute("data-theme") === "dark" ? "light" : "dark";
      document.documentElement.setAttribute("data-theme", next);
      document.getElementById("themeBtn").textContent = next === "dark" ? "Light" : "Dark";
    });

    renderSvg();
    renderNodeList();
    renderInspector();
    renderHosts();
    renderTools();
"##;
