//! Self-contained CPU-Z style tabbed HTML / Web UI renderer.
//!
//! Works identically in two modes:
//! - Static single-file HTML export (`--html`, `live_mode = false`): embeds the full
//!   `HostSnapshot` JSON inline so it works completely offline.
//! - Built-in live web server (`--web`, `live_mode = true`): starts with the initial
//!   snapshot and polls `/api/snapshot` live with selectable refresh intervals.

use crate::json::serialize_host_snapshot;
use crate::model::HostSnapshot;

pub fn render_cpuz_html(host: &HostSnapshot, live_mode: bool) -> String {
    let initial_json = serialize_host_snapshot(host);
    let live_flag = if live_mode { "true" } else { "false" };
    let title = format!(
        "GAUDI2-Z — {} ({} unit{})",
        escape_html(&host.hostname),
        host.devices.len(),
        if host.devices.len() == 1 { "" } else { "s" }
    );

    HTML_TEMPLATE
        .replace("__LOGO__", &base64(include_bytes!("assets/gaudi2-z.png")))
        .replace("__TITLE__", &title)
        .replace("__LIVE_MODE__", live_flag)
        .replace("__INITIAL_JSON__", &initial_json)
}

// Keep the artwork in a single PNG and the report self-contained in both modes.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut word = [0; 4];
        word[1..=chunk.len()].copy_from_slice(chunk);
        let bits = u32::from_be_bytes(word);
        for shift in [18, 12, 6, 0] {
            out.push(ALPHABET[((bits >> shift) & 63) as usize] as char);
        }
        if chunk.len() < 3 {
            out.truncate(out.len() - (3 - chunk.len()));
            out.push_str(if chunk.len() == 1 { "==" } else { "=" });
        }
    }
    out
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const HTML_TEMPLATE: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>__TITLE__</title>
<link rel="icon" type="image/png" href="data:image/png;base64,__LOGO__" />
<style>
:root {
  --bg: #0c1118;
  --panel: #131a24;
  --panel2: #182230;
  --field-bg: #0d131c;
  --border: #28364a;
  --border-hi: #3a5172;
  --text: #e6edf7;
  --muted: #8b9bb4;
  --accent: #3b82f6;
  --accent-hi: #60a5fa;
  --accent-bg: rgba(59, 130, 246, 0.14);
  --green: #22c55e;
  --green-bg: rgba(34, 197, 94, 0.14);
  --amber: #f59e0b;
  --amber-bg: rgba(245, 158, 11, 0.15);
  --red: #ef4444;
  --red-bg: rgba(239, 68, 68, 0.15);
  --cyan: #06b6d4;
  --cyan-bg: rgba(6, 182, 212, 0.15);
  --purple: #a855f7;
  --mono: ui-monospace, "Cascadia Code", "JetBrains Mono", "Fira Code", Menlo, Consolas, monospace;
  --sans: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Inter, sans-serif;
}
body.classic {
  --bg: #d4d9e2;
  --panel: #eef1f6;
  --panel2: #e2e7f0;
  --field-bg: #ffffff;
  --border: #9aa7bc;
  --border-hi: #56739d;
  --text: #111827;
  --muted: #4b5563;
  --accent: #1d4ed8;
  --accent-hi: #1e40af;
  --accent-bg: rgba(29, 78, 216, 0.12);
  --green: #15803d;
  --green-bg: rgba(21, 128, 61, 0.12);
  --amber: #b45309;
  --amber-bg: rgba(180, 83, 9, 0.12);
  --red: #b91c1c;
  --red-bg: rgba(185, 28, 28, 0.12);
  --cyan: #0e7490;
  --cyan-bg: rgba(14, 116, 144, 0.12);
}
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; background: var(--bg); color: var(--text); font-family: var(--sans); font-size: 13px; line-height: 1.4; }
.app { max-width: 1180px; margin: 14px auto; padding: 0 12px 24px; }

/* CPU-Z Window Shell */
.window {
  background: var(--panel);
  border: 1px solid var(--border-hi);
  border-radius: 8px;
  box-shadow: 0 14px 40px rgba(0,0,0,0.42);
  overflow: hidden;
}
.titlebar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 14px;
  background: linear-gradient(90deg, #102446 0%, #173463 55%, #122645 100%);
  color: #f3f7ff;
  border-bottom: 1px solid var(--border-hi);
}
.brand {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px 14px;
  overflow-wrap: anywhere;
}
.brand-badge {
  display: flex;
  align-items: center;
  gap: 8px;
  color: #fff;
  font-size: 18px;
  font-weight: 800;
  letter-spacing: -0.4px;
}
.brand-badge img { margin: -4px -14px; }
.brand-title { font-weight: 700; font-size: 14px; letter-spacing: 0.2px; }
.brand-sub { font-size: 11px; color: #b9d1f4; font-family: var(--mono); }

.toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}
.toolbar select, .toolbar button {
  background: rgba(12, 20, 34, 0.72);
  color: #f0f6ff;
  border: 1px solid rgba(147, 197, 253, 0.35);
  border-radius: 5px;
  padding: 4px 9px;
  font-size: 12px;
  font-family: var(--sans);
  cursor: pointer;
}
.toolbar select { font-family: var(--mono); }
.toolbar button:hover, .toolbar select:hover { border-color: #93c5fd; background: rgba(30, 58, 108, 0.8); }
.live-pill {
  display: inline-flex; align-items: center; gap: 6px;
  font-family: var(--mono); font-size: 11px;
  padding: 3px 8px; border-radius: 99px;
  background: rgba(15, 23, 42, 0.7); border: 1px solid rgba(148, 163, 184, 0.35);
}
.dot { width: 8px; height: 8px; border-radius: 50%; background: #64748b; display: inline-block; }
.dot.live { background: #22c55e; box-shadow: 0 0 8px #22c55e; }
.dot.err { background: #ef4444; }

/* CPU-Z Tabs Bar */
.tabs {
  display: flex;
  flex-wrap: wrap;
  gap: 2px;
  padding: 8px 10px 0;
  background: var(--panel2);
  border-bottom: 1px solid var(--border);
}
.tab-btn {
  appearance: none;
  background: transparent;
  color: var(--muted);
  border: 1px solid transparent;
  border-bottom: none;
  border-radius: 6px 6px 0 0;
  padding: 6px 11px;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  position: relative;
  top: 1px;
}
.tab-btn:hover { color: var(--text); background: var(--accent-bg); }
.tab-btn.active {
  background: var(--panel);
  color: var(--accent-hi);
  border-color: var(--border);
  border-bottom: 1px solid var(--panel);
}
.tab-num {
  font-family: var(--mono);
  font-size: 10px;
  opacity: 0.7;
}

/* Main Content Area */
.content { padding: 12px 14px 14px; }
.grid-2 { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; }
.grid-3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px; }
@media (max-width: 860px) { .grid-2, .grid-3 { grid-template-columns: 1fr; } }

/* Authentic CPU-Z Fieldset Group Boxes */
fieldset.cpuz-box {
  border: 1px solid var(--border);
  border-radius: 6px;
  padding: 8px 11px 10px;
  margin: 0 0 10px;
  background: var(--panel);
  min-width: 0;
}
fieldset.cpuz-box legend {
  padding: 0 7px;
  font-size: 11px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.65px;
  color: var(--accent-hi);
}
.kv-grid {
  display: grid;
  grid-template-columns: 155px minmax(0, 1fr);
  gap: 5px 8px;
  align-items: center;
}
.kv-grid.compact { grid-template-columns: 135px minmax(0, 1fr); }
.kv-label {
  color: var(--muted);
  font-size: 11.5px;
  font-weight: 500;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.kv-val {
  background: var(--field-bg);
  border: 1px solid var(--border);
  border-radius: 4px;
  padding: 3px 7px;
  font-family: var(--mono);
  font-size: 11.5px;
  color: var(--text);
  overflow-wrap: anywhere;
  min-height: 23px;
}
.kv-val.ok { border-color: rgba(34,197,94,0.45); color: var(--green); background: var(--green-bg); font-weight: 600; }
.kv-val.warn { border-color: rgba(245,158,11,0.45); color: var(--amber); background: var(--amber-bg); font-weight: 600; }
.kv-val.bad { border-color: rgba(239,68,68,0.5); color: var(--red); background: var(--red-bg); font-weight: 600; }

/* ASIC Top Hero Strip (like CPU-Z Processor box with logo) */
.asic-hero {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 156px;
  gap: 12px;
  align-items: start;
}
@media (max-width: 720px) { .asic-hero { grid-template-columns: 1fr; } }
.die-emblem {
  border: 1px solid var(--border-hi);
  border-radius: 6px;
  background: linear-gradient(155deg, #0d1f3d, #0a1426 60%, #102a49);
  color: #e6f2ff;
  padding: 12px 10px;
  text-align: center;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
}
.die-emblem .em-vendor { font-size: 10px; letter-spacing: 1.4px; color: #7dd3fc; text-transform: uppercase; font-weight: 700; }
.die-emblem .em-name { font-size: 20px; font-weight: 800; letter-spacing: 0.4px; line-height: 1.1; }
.die-emblem .em-sku { font-family: var(--mono); font-size: 12px; color: #93c5fd; font-weight: 700; }
.die-emblem .em-sub { font-family: var(--mono); font-size: 10px; color: #94a3b8; }
.die-emblem .em-pill {
  margin-top: 5px; font-family: var(--mono); font-size: 10px; font-weight: 700;
  padding: 2px 8px; border-radius: 99px;
}
.em-pill.clean { background: rgba(34,197,94,0.2); color: #4ade80; border: 1px solid rgba(74,222,128,0.4); }
.em-pill.binned { background: rgba(239,68,68,0.2); color: #f87171; border: 1px solid rgba(248,113,113,0.45); }
.em-pill.partial { background: rgba(245,158,11,0.2); color: #fbbf24; border: 1px solid rgba(251,191,36,0.45); }

/* Badges & Progress Bars */
.badge {
  display: inline-block;
  font-family: var(--mono);
  font-size: 10.5px;
  font-weight: 700;
  padding: 1px 6px;
  border-radius: 4px;
  border: 1px solid transparent;
  vertical-align: middle;
}
.badge.green { background: var(--green-bg); color: var(--green); border-color: rgba(34,197,94,0.4); }
.badge.cyan { background: var(--cyan-bg); color: var(--cyan); border-color: rgba(6,182,212,0.4); }
.badge.amber { background: var(--amber-bg); color: var(--amber); border-color: rgba(245,158,11,0.4); }
.badge.red { background: var(--red-bg); color: var(--red); border-color: rgba(239,68,68,0.45); }
.badge.muted { background: var(--panel2); color: var(--muted); border-color: var(--border); }

.bar-wrap {
  width: 100%; height: 9px; background: var(--field-bg);
  border: 1px solid var(--border); border-radius: 99px; overflow: hidden;
}
.bar-fill { height: 100%; background: linear-gradient(90deg, #2563eb, #06b6d4); transition: width 0.25s; }
.bar-fill.green { background: linear-gradient(90deg, #16a34a, #22c55e); }
.bar-fill.amber { background: linear-gradient(90deg, #d97706, #f59e0b); }
.bar-fill.red { background: linear-gradient(90deg, #dc2626, #ef4444); }

/* Visual Silicon Die Map */
.dcore-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; }
@media (max-width: 820px) { .dcore-grid { grid-template-columns: 1fr; } }
.dcore-card {
  background: var(--field-bg);
  border: 1px solid var(--border);
  border-radius: 6px;
  padding: 8px 10px;
}
.dcore-head {
  display: flex; justify-content: space-between; align-items: center;
  font-family: var(--mono); font-size: 11px; font-weight: 700; color: var(--accent-hi);
  margin-bottom: 6px;
}
.chip-row { display: flex; flex-wrap: wrap; gap: 5px; margin-bottom: 5px; }
.chip {
  font-family: var(--mono); font-size: 10.5px; font-weight: 700;
  padding: 3px 6px; border-radius: 4px; border: 1px solid var(--border);
  text-align: center; min-width: 58px;
}
.chip.ACTIVE { background: var(--green-bg); color: var(--green); border-color: rgba(34,197,94,0.45); }
.chip.SPARE-PARKED { background: var(--cyan-bg); color: var(--cyan); border-color: rgba(6,182,212,0.45); border-style: dashed; }
.chip.SPARE-ACTIVE { background: var(--amber-bg); color: var(--amber); border-color: rgba(245,158,11,0.55); }
.chip.BINNED { background: var(--red-bg); color: var(--red); border-color: rgba(239,68,68,0.6); text-decoration: line-through; }
.chip.DISABLED { background: var(--panel2); color: var(--muted); border-color: var(--border); opacity: 0.65; }

.legend-strip {
  display: flex; flex-wrap: wrap; gap: 12px; align-items: center;
  font-size: 11px; color: var(--muted); margin-bottom: 8px;
}

/* Tables */
table.data-table {
  width: 100%; border-collapse: collapse; font-family: var(--mono); font-size: 11.5px;
}
table.data-table th {
  text-align: left; padding: 5px 7px; font-size: 10.5px; text-transform: uppercase;
  letter-spacing: 0.4px; color: var(--muted); border-bottom: 1px solid var(--border);
  background: var(--panel2);
}
table.data-table td {
  padding: 4px 7px; border-bottom: 1px solid rgba(100,116,139,0.16); vertical-align: middle;
}
table.data-table tr:hover td { background: var(--accent-bg); }
table.data-table tr.clickable { cursor: pointer; }
.num { text-align: right !important; }

/* NIC 24-Port Matrix */
.nic-grid {
  display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 6px;
}
@media (max-width: 780px) { .nic-grid { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
.nic-cell {
  background: var(--field-bg); border: 1px solid var(--border); border-radius: 5px;
  padding: 5px 7px; font-family: var(--mono); font-size: 10.5px;
}
.nic-cell.up { border-color: rgba(34,197,94,0.5); background: var(--green-bg); }
.nic-cell .nic-top { display: flex; justify-content: space-between; font-weight: 700; }
.nic-cell .nic-sub { font-size: 9.5px; color: var(--muted); margin-top: 2px; }

/* PVT Voltage Mini Grid */
.pvt-grid {
  display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 5px;
}
@media (max-width: 720px) { .pvt-grid { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
.pvt-cell {
  background: var(--field-bg); border: 1px solid var(--border); border-radius: 4px;
  padding: 4px 6px; font-family: var(--mono); font-size: 10.5px;
  display: flex; justify-content: space-between;
}

.footer {
  display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 8px;
  padding: 8px 14px; background: var(--panel2); border-top: 1px solid var(--border);
  font-size: 11px; color: var(--muted); font-family: var(--mono);
}
.mono-wrap { font-family: var(--mono); font-size: 11px; word-break: break-all; }
.kpi-strip { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; margin-bottom: 10px; }
@media (max-width: 720px) { .kpi-strip { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
.kpi-card {
  background: var(--field-bg); border: 1px solid var(--border); border-radius: 6px; padding: 8px 10px;
}
.kpi-title { font-size: 10px; text-transform: uppercase; letter-spacing: 0.5px; color: var(--muted); font-weight: 700; }
.kpi-val { font-family: var(--mono); font-size: 17px; font-weight: 800; color: var(--text); margin-top: 2px; }
.kpi-sub { font-family: var(--mono); font-size: 10.5px; color: var(--muted); margin-top: 2px; }
</style>
</head>
<body>
<div class="app">
  <div class="window">
    <div class="titlebar">
      <div class="brand">
        <span class="brand-badge">
          <img src="data:image/png;base64,__LOGO__" width="72" height="48" alt="" />
          Gaudi2-Z
        </span>
        <div>
          <div class="brand-title">Intel / Habana Gaudi 2 Hardware &amp; Binning Inspector</div>
          <div class="brand-sub" id="host-meta">Loading…</div>
        </div>
      </div>
      <div class="toolbar">
        <select id="dev-select" title="Select Gaudi Unit"></select>
        <span class="live-pill" id="live-pill"><span class="dot" id="live-dot"></span><span id="live-label">SNAPSHOT</span></span>
        <select id="poll-select" title="Auto-refresh interval" style="display:none">
          <option value="0">Auto: Off</option>
          <option value="1000">Auto: 1s</option>
          <option value="2000" selected>Auto: 2s</option>
          <option value="5000">Auto: 5s</option>
        </select>
        <button id="btn-refresh" style="display:none" title="Refresh live telemetry">↻ Refresh</button>
        <button id="btn-theme" title="Toggle Dark / Classic CPU-Z theme">Theme</button>
        <button id="btn-json" title="Download full JSON report">Save JSON</button>
      </div>
    </div>

    <div class="tabs" id="tab-bar"></div>
    <div class="content" id="tab-content"></div>

    <div class="footer">
      <span id="footer-left">GAUDI2-Z</span>
      <span id="footer-right">Keys: 0–9 switch tabs · [ / ] switch card</span>
    </div>
  </div>
</div>

<script id="gaudi2z-initial-data" type="application/json">__INITIAL_JSON__</script>
<script>
(() => {
  const LIVE_MODE = __LIVE_MODE__;
  let snapshot = JSON.parse(document.getElementById("gaudi2z-initial-data").textContent);
  let activeDev = 0;
  let activeTab = (snapshot.devices && snapshot.devices.length > 1) ? "fleet" : "asic";
  let pollTimer = null;

  const TABS = [
    { id: "fleet",    key: "0", label: "Fleet" },
    { id: "asic",     key: "1", label: "ASIC" },
    { id: "binning",  key: "2", label: "Binning & Die" },
    { id: "clocks",   key: "3", label: "Clocks & PLLs" },
    { id: "memory",   key: "4", label: "Memory & HBM" },
    { id: "sensors",  key: "5", label: "Sensors & Power" },
    { id: "eeprom",   key: "6", label: "Board & EEPROM" },
    { id: "firmware", key: "7", label: "Firmware & Sec" },
    { id: "pcienet",  key: "8", label: "PCIe & RoCE" },
    { id: "health",   key: "9", label: "Health & Driver" }
  ];

  const esc = (v) => String(v ?? "").replace(/&/g,"&amp;").replace(/</g,"&lt;").replace(/>/g,"&gt;").replace(/"/g,"&quot;");
  const fmtBytes = (b) => {
    if (b == null) return "N/A";
    const GiB = 1073741824, MiB = 1048576, KiB = 1024;
    if (b >= GiB) return (b % GiB === 0 ? (b / GiB) : (b / GiB).toFixed(2)) + " GiB";
    if (b >= MiB) return (b % MiB === 0 ? (b / MiB) : (b / MiB).toFixed(2)) + " MiB";
    if (b >= KiB) return (b / KiB).toFixed(1) + " KiB";
    return b + " B";
  };
  const fmtW = (mw) => mw == null ? "N/A" : (mw / 1000).toFixed(2) + " W";
  const fmtW0 = (mw) => mw == null ? "N/A" : Math.round(mw / 1000) + " W";
  const kv = (label, val, cls = "") => `<div class="kv-label">${esc(label)}</div><div class="kv-val ${cls}">${val}</div>`;
  const kve = (label, val, cls = "") => kv(label, esc(val ?? "N/A"), cls);
  const chipCls = (st) => st.replace(/\s+/g, "-");
  const maxDieTemp = (d) => {
    const ts = d.sensors?.temperatures?.filter(t => t.group === "On-Die" || t.index <= 4) || [];
    if (!ts.length) return null;
    return Math.max(...ts.map(t => t.input_c));
  };
  const pllMhz = (d, name) => {
    const p = (d.plls || []).find(x => x.name === name);
    return p ? p.outputs_mhz[0] : null;
  };

  function buildDeviceSelect(forceSelect = false) {
    const sel = document.getElementById("dev-select");
    const devs = snapshot.devices || [];
    const want = devs.length
      ? devs.map((d, idx) => {
          const mod = d.module_id != null ? `Mod ${d.module_id}` : d.accel_name;
          return {
            val: String(idx),
            text: `#${d.index} ${d.card_name || d.device_type_sysfs} (${d.pci_bdf} · ${mod})`,
          };
        })
      : [{ val: "0", text: "No Gaudi devices" }];

    while (sel.options.length > want.length) {
      sel.remove(sel.options.length - 1);
    }
    want.forEach((item, idx) => {
      let opt = sel.options[idx];
      if (!opt) {
        opt = document.createElement("option");
        sel.add(opt);
      }
      if (opt.value !== item.val) opt.value = item.val;
      if (opt.textContent !== item.text) opt.textContent = item.text;
    });
    const wantVal = String(devs.length ? activeDev : 0);
    if ((forceSelect || document.activeElement !== sel) && sel.value !== wantVal) {
      sel.value = wantVal;
    }
  }

  let tabsBuilt = false;
  function buildTabs() {
    const bar = document.getElementById("tab-bar");
    if (!tabsBuilt) {
      bar.innerHTML = "";
      TABS.forEach(t => {
        const btn = document.createElement("button");
        btn.className = "tab-btn";
        btn.dataset.tab = t.id;
        btn.innerHTML = `<span class="tab-num">[${t.key}]</span>${esc(t.label)}`;
        btn.onclick = () => { activeTab = t.id; render(true); };
        bar.appendChild(btn);
      });
      tabsBuilt = true;
    }
    bar.querySelectorAll(".tab-btn").forEach(btn => {
      btn.classList.toggle("active", btn.dataset.tab === activeTab);
    });
  }

  function renderFleet() {
    const devs = snapshot.devices || [];
    if (!devs.length) return `<fieldset class="cpuz-box"><legend>Fleet</legend>No Gaudi units detected on this host.</fieldset>`;
    const totalPwr = devs.reduce((a, d) => a + (d.power_cur_mw || 0), 0);
    const totalHbm = devs.reduce((a, d) => a + (d.memory?.dram_total_bytes || 0), 0);
    const cleanCount = devs.filter(d => d.binning?.raw_from_cpucp && !d.binning?.any_primary_core_binned).length;
    const linksUp = devs.reduce((a, d) => a + (d.network?.ports_up || 0), 0);
    const linksTot = devs.reduce((a, d) => a + (d.network?.ports_total || 0), 0);

    const rows = devs.map((d, idx) => {
      const dt = maxDieTemp(d);
      const binBadge = !d.binning?.raw_from_cpucp
        ? `<span class="badge amber">PARTIAL</span>`
        : d.binning.any_primary_core_binned
          ? `<span class="badge red">BINNED</span>`
          : `<span class="badge green">CLEAN DIE</span>`;
      const stBadge = d.status === "Operational"
        ? `<span class="badge green">Operational</span>`
        : `<span class="badge amber">${esc(d.status)}</span>`;
      return `<tr class="clickable" data-idx="${idx}">
        <td><strong>#${d.index}</strong> (${esc(d.accel_name)})</td>
        <td>${esc(d.pci_bdf)}</td>
        <td><strong>${esc(d.card_name)}</strong></td>
        <td class="num">${d.module_id ?? "-"}</td>
        <td>${stBadge}</td>
        <td class="num">${dt != null ? dt.toFixed(1) + " °C" : "-"}</td>
        <td class="num">${fmtW(d.power_cur_mw)}</td>
        <td class="num">${d.clk_cur_mhz ?? "-"} MHz</td>
        <td class="num">${d.utilization_pct != null ? d.utilization_pct + "%" : "-"}</td>
        <td class="num">${fmtBytes(d.memory?.dram_free_bytes)}</td>
        <td class="num">${d.network?.ports_up ?? 0}/${d.network?.ports_total ?? 24}</td>
        <td>${binBadge}</td>
      </tr>`;
    }).join("");

    return `
      <div class="kpi-strip">
        <div class="kpi-card"><div class="kpi-title">Detected Units</div><div class="kpi-val">${devs.length}</div><div class="kpi-sub">${cleanCount}/${devs.length} verified clean dies</div></div>
        <div class="kpi-card"><div class="kpi-title">Aggregate HBM2E</div><div class="kpi-val">${fmtBytes(totalHbm)}</div><div class="kpi-sub">${devs.reduce((a,d)=>a+(d.cores?.tpc_enabled_count||0),0)} active TPCs · ${devs.reduce((a,d)=>a+(d.cores?.mme_enabled_count||0),0)} MMEs</div></div>
        <div class="kpi-card"><div class="kpi-title">Aggregate Power</div><div class="kpi-val">${fmtW(totalPwr)}</div><div class="kpi-sub">Combined board draw</div></div>
        <div class="kpi-card"><div class="kpi-title">RoCE Fabric Links</div><div class="kpi-val">${linksUp} / ${linksTot}</div><div class="kpi-sub">Active across all units</div></div>
      </div>
      <fieldset class="cpuz-box">
        <legend>Multi-Gaudi Fleet Overview (click any unit to inspect)</legend>
        <div style="overflow-x:auto">
          <table class="data-table">
            <thead><tr>
              <th>Unit</th><th>PCI BDF</th><th>Card</th><th class="num">Mod</th><th>Status</th>
              <th class="num">Max Die</th><th class="num">Power</th><th class="num">MME Clk</th>
              <th class="num">Util</th><th class="num">HBM Free</th><th class="num">RoCE Up</th><th>Binning</th>
            </tr></thead>
            <tbody>${rows}</tbody>
          </table>
        </div>
      </fieldset>`;
  }

  function renderAsic(d) {
    const dt = maxDieTemp(d);
    const binCls = !d.binning.raw_from_cpucp ? "partial" : (d.binning.any_primary_core_binned ? "binned" : "clean");
    const binShort = !d.binning.raw_from_cpucp ? "MASK PARTIAL" : (d.binning.any_primary_core_binned ? "BINNED DIE" : "CLEAN DIE");
    const binBoxCls = !d.binning.raw_from_cpucp ? "warn" : (d.binning.any_primary_core_binned ? "bad" : "ok");
    const idleText = d.is_idle === true ? "Idle" : (d.is_idle === false ? "Busy: " + (d.busy_engines || []).join(", ") : "N/A");
    const hbmFree = d.memory?.dram_free_bytes;
    const hbmUser = d.memory?.dram_user_bytes || 0;
    const hbmUsed = hbmFree != null ? Math.max(0, hbmUser - hbmFree) : null;

    return `
      ${d.control_access_error ? `<div class="kv-val warn" style="margin-bottom:10px">⚠ ${esc(d.control_access_error)}</div>` : ""}
      <fieldset class="cpuz-box">
        <legend>Processor / ASIC</legend>
        <div class="asic-hero">
          <div class="kv-grid">
            ${kve("Name", d.device_model)}
            ${kve("Card / Form Factor", `${d.card_name}  ·  ${d.card_type || "Unknown"}  ·  Module ID ${d.module_id ?? "N/A"}`)}
            ${kve("PCI Address", `${d.pci_bdf}  (${d.accel_name} / ${d.control_dev_path})`)}
            ${kve("PCI ID / Revision", `Vendor ${d.vendor_id}  ·  Device ${d.device_id}  ·  Subsys ${d.subsys_vendor_id}:${d.subsys_device_id}  ·  Rev ${d.revision_id}`)}
            ${kve("Server Topology", d.server_type ? `${d.server_type} (id=${d.server_type_id})` : "N/A")}
            ${kve("Silicon Fuse ID", d.fuse_version || "N/A")}
            ${kve("Package / Interposer", `Interposer Rev ${d.interposer_version ?? "-"}  ·  Substrate Rev ${d.substrate_version ?? "-"}`)}
            ${kve("Silicon Binning", d.binning.verdict, binBoxCls)}
          </div>
          <div class="die-emblem">
            <div class="em-vendor">INTEL · HABANA</div>
            <div class="em-name">GAUDI 2</div>
            <div class="em-sku">${esc(d.card_name)}</div>
            <div class="em-sub">${esc(d.eeprom?.board_description || "HL-2080")} · Rev ${esc(d.revision_id)}</div>
            <div class="em-sub">Mod #${d.module_id ?? "-"} · ${esc(d.pcie?.current_link_speed || "")}</div>
            <span class="em-pill ${binCls}">${binShort}</span>
          </div>
        </div>
      </fieldset>

      <div class="grid-2">
        <fieldset class="cpuz-box">
          <legend>Compute &amp; Engine Topology</legend>
          <div class="kv-grid compact">
            ${kve("TPC Cores (SIMD)", `${d.cores.tpc_enabled_count} / 25  (24 primary + 1 spare)  [${d.cores.tpc_enabled_mask}]`)}
            ${kve("MME Cores (Matrix)", `${d.cores.mme_enabled_count} / 4  ·  Master/Slave: ${d.mme_master_slave_mode ? "2×2 Enabled" : "No"}  [${d.cores.mme_enabled_mask}]`)}
            ${kve("EDMA Engines", `${d.cores.edma_enabled_count} / 8  [${d.cores.edma_enabled_mask}]`)}
            ${kve("Video Decoders", `${d.cores.decoder_enabled_count} / 10  (9 primary + 1 spare)  [${d.cores.decoder_enabled_mask}]`)}
            ${kve("Rotators", `${d.cores.rotator_enabled_count} / 2  [${d.cores.rotator_enabled_mask}]`)}
            ${kve("Scheduler ARCs", `${d.cores.sched_arc_enabled_count} / 6  [${d.cores.sched_arc_enabled_mask}]`)}
            ${kve("Integrated RoCE NICs", `${d.network.ports_up} UP / 24 enabled  (ext mask ${d.cores.nic_ports_external_mask})`)}
            ${kve("On-Die Shared SRAM", `${fmtBytes(d.memory.sram_size_bytes)}  @  ${d.memory.sram_base_addr}`)}
          </div>
        </fieldset>

        <fieldset class="cpuz-box">
          <legend>Clocks, Power &amp; Live State</legend>
          <div class="kv-grid compact">
            ${kve("Operational Status", `${d.status}  ·  ${idleText}`, d.status === "Operational" ? "ok" : "warn")}
            ${kve("Utilization / P-State", `${d.utilization_pct ?? "-"}%   ·   Active: ${d.current_p_state != null ? "P" + d.current_p_state : "N/A"}   (Supported: ${(d.supported_p_states||[]).map(x=>"P"+x).join(", ") || "N/A"})`)}
            ${kve("MME Core Clock", `${d.clk_cur_mhz ?? "-"} MHz  (Max Cap: ${d.clk_max_mhz ?? "-"} MHz)`)}
            ${kve("TPC / HBM / Mesh", `TPC ${pllMhz(d,"TPC") ?? "-"} MHz  ·  HBM ${pllMhz(d,"HBM") ?? "-"} MHz  ·  MESH ${pllMhz(d,"MESH") ?? "-"} MHz`)}
            ${kve("Live Power / Cap", `${fmtW(d.power_cur_mw)}  /  ${fmtW0(d.power_max_cap_mw)} cap  (Range ${fmtW0(d.power_limit_min_mw)}–${fmtW0(d.power_limit_max_mw)})`)}
            ${kve("Max Die Temp", dt != null ? `${dt.toFixed(1)} °C` : "N/A")}
            ${kve("HBM2E Memory", `${fmtBytes(d.memory.dram_total_bytes)} total  ·  ${hbmUsed != null ? fmtBytes(hbmUsed) + " used / " + fmtBytes(hbmFree) + " free" : fmtBytes(d.memory.dram_user_bytes) + " user"}`)}
            ${kve("PCIe Interface", `${d.pcie.current_link_speed} ×${d.pcie.current_link_width}  (Max ${d.pcie.max_link_speed} ×${d.pcie.max_link_width})  ·  ODP: ${d.odp_supported ? "Yes" : "No"}`)}
          </div>
        </fieldset>
      </div>`;
  }

  function renderBinning(d) {
    const b = d.binning;
    const verdictCls = !b.raw_from_cpucp ? "warn" : (b.any_primary_core_binned ? "bad" : "ok");
    const chip = (u, shortName) => `<div class="chip ${chipCls(u.state)}" title="${esc(u.name)} — ${esc(u.state)}">${esc(shortName)}</div>`;

    const dcoreCards = [0, 1, 2, 3].map(dc => {
      const tpcs = (b.tpcs || []).slice(dc * 6, dc * 6 + 6);
      const spareTpc = dc === 0 ? b.tpcs?.[24] : null;
      const mme = b.mmes?.[dc];
      const edmas = (b.edmas || []).slice(dc * 2, dc * 2 + 2);
      const vdecs = (b.vdecs || []).slice(dc * 2, dc * 2 + 2);
      return `<div class="dcore-card">
        <div class="dcore-head"><span>DCORE ${dc}</span><span>6 TPC · 1 MME · 2 EDMA · 2 VDEC</span></div>
        <div class="chip-row">
          ${tpcs.map(u => chip(u, `TPC${String(u.bit).padStart(2,"0")}`)).join("")}
          ${spareTpc ? chip(spareTpc, "TPC24★") : ""}
        </div>
        <div class="chip-row">
          ${mme ? chip(mme, `MME${dc}`) : ""}
          ${edmas.map(u => chip(u, `EDMA${u.bit}`)).join("")}
          ${vdecs.map(u => chip(u, `VDEC${u.bit}`)).join("")}
        </div>
      </div>`;
    }).join("");

    const maskRows = [
      ["TPC (25 phys)", b.tpc_binning_mask, d.cores.tpc_enabled_mask, b.tpc_summary],
      ["Video Decoders (10 phys)", b.decoder_binning_mask, d.cores.decoder_enabled_mask, b.vdec_summary],
      ["MME Cores / EU Slice", b.mme_binning_mask, d.cores.mme_enabled_mask, b.mme_summary],
      ["HBM2E Stacks (6 phys)", b.dram_binning_mask, `${Math.round((d.memory.dram_total_bytes||0)/17179869184)}/6 stacks`, b.hbm_summary],
      ["EDMA Engines (8 phys)", b.edma_binning_mask, d.cores.edma_enabled_mask, b.edma_summary],
      ["XBAR Edge (4 phys)", b.xbar_binning_mask, "hardware", b.xbar_summary],
      ["On-Die SRAM (48 MiB)", b.sram_binning != null ? `0x${b.sram_binning.toString(16).padStart(2,"0")}` : null, fmtBytes(d.memory.sram_size_bytes), b.sram_summary],
      ["Rotators (2 phys)", b.rot_binning_mask, d.cores.rotator_enabled_mask, b.rot_summary],
      ["Memory Repair Flag", b.memory_repair_flag != null ? `0x${b.memory_repair_flag.toString(16).padStart(2,"0")}` : null, "eFuse", b.memory_repair_flag === 0 ? "0 (no eFuse memory repair flagged)" : "Non-zero"]
    ].map(([sub, raw, eff, sum]) => `<tr>
      <td><strong>${esc(sub)}</strong></td>
      <td>${esc(raw ?? "N/A")}</td>
      <td>${esc(eff)}</td>
      <td>${esc(sum)}</td>
    </tr>`).join("");

    return `
      <fieldset class="cpuz-box">
        <legend>Silicon Binning Verdict (Signed Live cpucp_info eFuse Masks)</legend>
        <div class="kv-grid">
          ${kve("Overall Verdict", b.verdict, verdictCls)}
          ${kve("Telemetry Source", b.raw_from_cpucp ? "Live cryptographically signed struct cpucp_info (HL_INFO_DEV_SIGNED)" : "Effective hw_ip_info only (signed cpucp_info unavailable)")}
          ${kve("Spare Remapping Note", "On Gaudi 2, a single bad primary TPC (0..23) or VDEC (0..8) is transparently rerouted to spare DCORE0_TPC6 (bit 24) / PCIE_VDEC1 (bit 9) while hw_ip_info still reports 0x00ffffff / 0x1ff. Raw cpucp_info masks expose the true physical silicon state.")}
        </div>
      </fieldset>

      <fieldset class="cpuz-box">
        <legend>Physical Gaudi 2 Die Map</legend>
        <div class="legend-strip">
          <span><span class="chip ACTIVE" style="display:inline-block;padding:1px 6px;min-width:auto">ACTIVE</span> Primary active</span>
          <span><span class="chip SPARE-PARKED" style="display:inline-block;padding:1px 6px;min-width:auto">SPARE★</span> Redundant spare parked (clean die default)</span>
          <span><span class="chip SPARE-ACTIVE" style="display:inline-block;padding:1px 6px;min-width:auto">SPARE ACTIVE</span> Spare substituting for a faulty core</span>
          <span><span class="chip BINNED" style="display:inline-block;padding:1px 6px;min-width:auto">BINNED</span> Faulty / isolated in eFuse</span>
        </div>
        <div class="dcore-grid">${dcoreCards}</div>
        <div class="grid-3" style="margin-top:10px">
          <div class="dcore-card">
            <div class="dcore-head"><span>HBM2E STACKS (6 × 16 GiB)</span></div>
            <div class="chip-row">${(b.hbms || []).map(u => chip(u, `HBM${u.bit}`)).join("")}</div>
          </div>
          <div class="dcore-card">
            <div class="dcore-head"><span>PCIE VDECs &amp; ROTATORS</span></div>
            <div class="chip-row">
              ${(b.vdecs || []).slice(8, 10).map(u => chip(u, u.is_spare ? `VDEC${u.bit}★` : `VDEC${u.bit}`)).join("")}
              ${(b.rotators || []).map(u => chip(u, `ROT${u.bit}`)).join("")}
            </div>
          </div>
          <div class="dcore-card">
            <div class="dcore-head"><span>XBAR EDGE CROSSBARS</span></div>
            <div class="chip-row">${(b.xbars || []).map(u => chip(u, `XBAR${u.bit}`)).join("")}</div>
          </div>
        </div>
      </fieldset>

      <fieldset class="cpuz-box">
        <legend>Raw eFuse Binning Masks vs Effective Driver Masks</legend>
        <div style="overflow-x:auto">
          <table class="data-table">
            <thead><tr><th>Subsystem</th><th>Raw cpucp_info Mask (1 = binned)</th><th>Effective hw_ip_info</th><th>Interpretation</th></tr></thead>
            <tbody>${maskRows}</tbody>
          </table>
        </div>
      </fieldset>`;
  }

  function renderClocks(d) {
    const th = d.throttle;
    const thText = !th ? "N/A"
      : (th.power_active || th.thermal_active)
        ? `${th.power_active ? "POWER " : ""}${th.thermal_active ? "THERMAL" : ""} ACTIVE`
        : "None Active";
    const thCls = !th ? "" : (th.power_active || th.thermal_active ? "bad" : "ok");

    const pllRows = (d.plls || []).map(p => `<tr>
      <td>${p.index}</td>
      <td><strong>${esc(p.name)}</strong></td>
      <td class="num"><strong>${p.outputs_mhz[0]} MHz</strong></td>
      <td class="num">${p.outputs_mhz[1]} MHz</td>
      <td class="num">${p.outputs_mhz[2]} MHz</td>
      <td class="num">${p.outputs_mhz[3]} MHz</td>
    </tr>`).join("");

    return `
      <div class="grid-2">
        <fieldset class="cpuz-box">
          <legend>Core Clock &amp; Performance States</legend>
          <div class="kv-grid compact">
            ${kve("Current MME Clock", d.clk_cur_mhz != null ? d.clk_cur_mhz + " MHz" : "N/A")}
            ${kve("Max Configured Clock", d.clk_max_mhz != null ? d.clk_max_mhz + " MHz" : "N/A")}
            ${kve("Current P-State", d.current_p_state != null ? "P" + d.current_p_state : "N/A")}
            ${kve("Supported P-States", (d.supported_p_states || []).map(x => "P" + x).join(", ") || "N/A")}
            ${kve("Firmware PLL Map", d.pll_map_hex ? "0x" + d.pll_map_hex : "N/A")}
            ${kve("PSOC PCI PLL", d.psoc_pci_pll ? `NR=${d.psoc_pci_pll.nr}  NF=${d.psoc_pci_pll.nf}  OD=${d.psoc_pci_pll.od}  DIV=${d.psoc_pci_pll.div_factor}` : "N/A")}
          </div>
        </fieldset>

        <fieldset class="cpuz-box">
          <legend>Clock Throttling Telemetry</legend>
          <div class="kv-grid compact">
            ${kve("Throttle Status", thText, thCls)}
            ${kve("Reason Bitmask", th ? "0x" + th.reason_mask.toString(16) : "N/A")}
            ${kve("Power Throttle Total", th ? `${(th.power_duration_ns / 1e9).toFixed(3)} s  (${th.power_duration_ns} ns)` : "N/A")}
            ${kve("Thermal Throttle Total", th ? `${(th.thermal_duration_ns / 1e9).toFixed(3)} s  (${th.thermal_duration_ns} ns)` : "N/A")}
            ${kve("Power Last Event µs", th ? String(th.power_timestamp_us) : "N/A")}
            ${kve("Thermal Last Event µs", th ? String(th.thermal_timestamp_us) : "N/A")}
          </div>
        </fieldset>
      </div>

      <fieldset class="cpuz-box">
        <legend>All 12 Hardware PLL Domains (4 Divider Outputs Each)</legend>
        <div style="overflow-x:auto">
          <table class="data-table">
            <thead><tr><th>Idx</th><th>PLL Domain</th><th class="num">OUT[0] (Primary)</th><th class="num">OUT[1]</th><th class="num">OUT[2]</th><th class="num">OUT[3]</th></tr></thead>
            <tbody>${pllRows || `<tr><td colspan="6">PLL readout unavailable</td></tr>`}</tbody>
          </table>
        </div>
      </fieldset>`;
  }

  function renderMemory(d) {
    const m = d.memory;
    const mp = d.module_params;
    const used = m.dram_free_bytes != null ? Math.max(0, m.dram_user_bytes - m.dram_free_bytes) : 0;
    const pct = m.dram_user_bytes > 0 ? Math.min(100, (used / m.dram_user_bytes) * 100) : 0;
    const smRows = (d.sync_managers || []).map(sm => `<tr>
      <td><strong>DCORE ${sm.dcore}</strong></td>
      <td class="num">${sm.first_available_sob}</td>
      <td class="num">${sm.first_available_mon}</td>
      <td class="num">${sm.first_available_cq}</td>
    </tr>`).join("");
    const rmaRows = (m.hbm_replaced_rows || []).map((r, i) => `<tr>
      <td>#${i}</td><td>HBM${r.hbm_idx}</td><td>${r.pc}</td><td>${r.sid}</td><td>${r.bank_idx}</td>
      <td>0x${r.row_addr.toString(16).padStart(4,"0")}</td><td>${esc(r.cause)}</td>
    </tr>`).join("");

    return `
      <div class="grid-2">
        <fieldset class="cpuz-box">
          <legend>HBM2E High-Bandwidth Memory</legend>
          <div style="margin-bottom:8px">
            <div style="display:flex;justify-content:space-between;font-family:var(--mono);font-size:11px;margin-bottom:3px">
              <span>Live HBM Usage: ${fmtBytes(used)} / ${fmtBytes(m.dram_user_bytes)} (${pct.toFixed(1)}%)</span>
              <span>Free: ${fmtBytes(m.dram_free_bytes)}</span>
            </div>
            <div class="bar-wrap"><div class="bar-fill ${pct > 85 ? "red" : pct > 60 ? "amber" : "green"}" style="width:${pct.toFixed(1)}%"></div></div>
          </div>
          <div class="kv-grid compact">
            ${kve("Total Physical HBM", `${fmtBytes(m.dram_total_bytes)}  (${Math.round(m.dram_total_bytes/17179869184)} stacks × 16 GiB)`)}
            ${kve("User / Reserved", `${fmtBytes(m.dram_user_bytes)} user  ·  ${fmtBytes(m.dram_reserved_bytes)} KMD/FW reserved`)}
            ${kve("HBM Page Size", `${fmtBytes(m.dram_page_size_bytes)}  (default alloc: ${fmtBytes(m.dram_default_alloc_page_bytes)})`)}
            ${kve("DMMU Base VA", m.dram_base_addr)}
            ${kve("Alloc Order Mask", m.alloc_page_order_mask ?? "N/A")}
            ${kve("HBM ECC / Scrambler", mp ? `ECC: ${mp.hbm_ecc ? "ON" : "OFF"}  ·  DRAM Scram: ${mp.dram_scrambler ? "ON" : "OFF"}  ·  Scrub: ${mp.dram_page_scrub ? "ON" : "OFF"}` : "N/A")}
          </div>
        </fieldset>

        <fieldset class="cpuz-box">
          <legend>On-Die Shared SRAM &amp; Sync Managers</legend>
          <div class="kv-grid compact" style="margin-bottom:10px">
            ${kve("Shared SRAM Size", fmtBytes(m.sram_size_bytes))}
            ${kve("SRAM Base Address", m.sram_base_addr)}
            ${kve("SRAM Scrambler", mp ? (mp.sram_scrambler ? "Enabled" : "Disabled") : "N/A")}
            ${kve("User Interrupts", `First IRQ ${d.cores.first_user_interrupt} · Count ${d.cores.num_user_interrupts} · TPC Assert ${d.cores.tpc_interrupt_id}`)}
            ${kve("Engine Intr Reg", d.cores.engine_core_interrupt_reg_addr)}
          </div>
          <table class="data-table">
            <thead><tr><th>DCORE</th><th class="num">First User SOB</th><th class="num">First User MON</th><th class="num">First User CQ</th></tr></thead>
            <tbody>${smRows || `<tr><td colspan="4">Sync manager info unavailable</td></tr>`}</tbody>
          </table>
        </fieldset>
      </div>

      <fieldset class="cpuz-box">
        <legend>HBM Row Repair / RMA Telemetry</legend>
        <div class="kv-grid" style="margin-bottom:8px">
          ${kve("Replaced Rows", `${(m.hbm_replaced_rows || []).length}`, (m.hbm_replaced_rows || []).length === 0 ? "ok" : "warn")}
          ${kve("Pending Row Replacements", `${m.hbm_pending_rows ?? "N/A"}`, m.hbm_pending_rows === 0 ? "ok" : "warn")}
        </div>
        ${rmaRows ? `<table class="data-table"><thead><tr><th>#</th><th>HBM</th><th>PC</th><th>SID</th><th>Bank</th><th>Row</th><th>Cause</th></tr></thead><tbody>${rmaRows}</tbody></table>` : ""}
      </fieldset>`;
  }

  function renderSensors(d) {
    const hw = d.sensors;
    const pwrW = d.power_cur_mw != null ? d.power_cur_mw / 1000 : (hw?.powers?.[0]?.input_w ?? null);
    const capW = d.power_max_cap_mw != null ? d.power_max_cap_mw / 1000 : 550;
    const peakW = hw?.powers?.[0]?.highest_w ?? null;
    const pwrPct = pwrW != null && capW > 0 ? Math.min(100, (pwrW / capW) * 100) : 0;

    const tempRows = (hw?.temperatures || []).map(t => {
      const crit = t.crit_c || 100;
      const pct = Math.min(100, Math.max(0, (t.input_c / crit) * 100));
      const cls = t.crit_c && t.input_c >= t.crit_c - 10 ? "red" : (t.input_c >= 70 ? "amber" : "green");
      return `<tr>
        <td>t${t.index}</td>
        <td><strong>${esc(t.label)}</strong></td>
        <td><span class="badge muted">${esc(t.group)}</span></td>
        <td class="num"><strong>${t.input_c.toFixed(1)} °C</strong></td>
        <td style="width:120px"><div class="bar-wrap"><div class="bar-fill ${cls}" style="width:${pct.toFixed(0)}%"></div></div></td>
        <td class="num">${t.highest_c != null ? t.highest_c.toFixed(1) + " °C" : "-"}</td>
        <td class="num">${t.crit_c != null ? t.crit_c.toFixed(0) + " °C" : "-"}</td>
        <td class="num">${t.offset_c != null ? (t.offset_c >= 0 ? "+" : "") + t.offset_c.toFixed(2) + "°" : "-"}</td>
      </tr>`;
    }).join("");

    const boardVolts = (hw?.voltages || []).filter(v => v.group !== "On-Die PVT");
    const pvtVolts = (hw?.voltages || []).filter(v => v.group === "On-Die PVT");

    return `
      <fieldset class="cpuz-box">
        <legend>Power &amp; Energy Telemetry</legend>
        <div style="margin-bottom:8px">
          <div style="display:flex;justify-content:space-between;font-family:var(--mono);font-size:11.5px;margin-bottom:3px">
            <span><strong>Live Power: ${pwrW != null ? pwrW.toFixed(2) + " W" : "N/A"}</strong> / ${capW.toFixed(0)} W Cap (${pwrPct.toFixed(1)}%)</span>
            <span>Peak Since Boot: ${peakW != null ? peakW.toFixed(2) + " W" : "N/A"}</span>
          </div>
          <div class="bar-wrap"><div class="bar-fill ${pwrPct > 90 ? "red" : pwrPct > 70 ? "amber" : "green"}" style="width:${pwrPct.toFixed(1)}%"></div></div>
        </div>
        <div class="kv-grid">
          ${kve("Allowed Power Cap Range", `${fmtW0(d.power_limit_min_mw)} – ${fmtW0(d.power_limit_max_mw)}`)}
          ${kve("Cumulative Energy", d.total_energy_mj != null ? `${(d.total_energy_mj / 3600000).toFixed(2)} Wh  (${(d.total_energy_mj / 1e9).toFixed(3)} MJ)` : "N/A")}
          ${kve("HWMON Driver / Sensors", hw ? `${hw.hwmon_name}  ·  ${hw.temperatures.length} temp, ${hw.voltages.length} volt, ${hw.currents.length} curr, ${hw.powers.length} power  (CpuCP active: ${hw.cpucp_active_sensor_count ?? "-"})` : "Unavailable")}
        </div>
      </fieldset>

      <fieldset class="cpuz-box">
        <legend>Temperatures (${hw?.temperatures?.length ?? 0} Channels · ${hw?.labels_verified ? "HL225 Verified Labels" : "Generic"})</legend>
        <div style="overflow-x:auto">
          <table class="data-table">
            <thead><tr><th>Ch</th><th>Sensor</th><th>Group</th><th class="num">Current</th><th>Headroom</th><th class="num">Peak</th><th class="num">Crit</th><th class="num">Offset</th></tr></thead>
            <tbody>${tempRows || `<tr><td colspan="8">No temperature channels</td></tr>`}</tbody>
          </table>
        </div>
      </fieldset>

      <div class="grid-2">
        <fieldset class="cpuz-box">
          <legend>Board &amp; VRM Voltage Rails (${boardVolts.length})</legend>
          <table class="data-table">
            <thead><tr><th>Ch</th><th>Rail</th><th class="num">Current</th><th class="num">Peak</th></tr></thead>
            <tbody>${boardVolts.map(v => `<tr><td>in${v.index}</td><td>${esc(v.label)}</td><td class="num"><strong>${v.input_v.toFixed(3)} V</strong></td><td class="num">${v.highest_v != null ? v.highest_v.toFixed(3) + " V" : "-"}</td></tr>`).join("")}</tbody>
          </table>
        </fieldset>

        <fieldset class="cpuz-box">
          <legend>Current Sensors (${hw?.currents?.length ?? 0}) &amp; On-Die PVT (${pvtVolts.length})</legend>
          <table class="data-table" style="margin-bottom:10px">
            <thead><tr><th>Ch</th><th>Sensor</th><th class="num">Current</th><th class="num">Peak</th></tr></thead>
            <tbody>${(hw?.currents || []).map(c => `<tr><td>curr${c.index}</td><td>${esc(c.label)}</td><td class="num"><strong>${c.input_a.toFixed(3)} A</strong></td><td class="num">${c.highest_a != null ? c.highest_a.toFixed(3) + " A" : "-"}</td></tr>`).join("")}</tbody>
          </table>
          ${pvtVolts.length ? `<div style="font-size:11px;color:var(--muted);margin-bottom:5px;font-weight:600">On-Die PVT Voltage Monitors (in00..in${pvtVolts[pvtVolts.length-1].index})</div>
          <div class="pvt-grid">${pvtVolts.map(v => `<div class="pvt-cell"><span>in${String(v.index).padStart(2,"0")}</span><strong>${v.input_v.toFixed(3)}V</strong></div>`).join("")}</div>` : ""}
        </fieldset>
      </div>`;
  }

  function renderEeprom(d) {
    const ee = d.eeprom;
    if (!ee) return `<fieldset class="cpuz-box"><legend>Board &amp; EEPROM</legend>EEPROM data not readable or unsupported layout.</fieldset>`;
    const macRows = (ee.mac_ranges || []).map(m => `<tr><td>MAC #${m.slot}</td><td><strong>${esc(m.base_mac)}</strong></td><td class="num">${m.count}</td></tr>`).join("");
    return `
      <div class="grid-2">
        <fieldset class="cpuz-box">
          <legend>Board FRU Identity (Habana EEPROM v${ee.layout_version})</legend>
          <div class="kv-grid compact">
            ${kve("Production Serial", ee.production_serial)}
            ${kve("PCB Part Number", ee.pcb_part_number)}
            ${kve("PCB Version", ee.pcb_ver)}
            ${kve("PCB Assembly Ver", ee.pcb_assembly_ver)}
            ${kve("Vendor Sys Product", ee.vendor_system_product)}
            ${kve("Board Description", ee.board_description)}
            ${kve("System Product HL", `HL-${ee.system_product_hl}  (HL Rev ${ee.hl_revision})`)}
            ${kve("Raw EEPROM Size", `${ee.raw_len} bytes (Layout v${ee.layout_version})`)}
          </div>
        </fieldset>

        <fieldset class="cpuz-box">
          <legend>Factory Limits, Integrity &amp; MAC Pool</legend>
          <div class="kv-grid compact" style="margin-bottom:10px">
            ${kve("Factory Max Power", `${ee.max_power_watts} W`)}
            ${kve("Factory Max Freq", `${ee.max_freq_mhz} MHz`)}
            ${kve("Factory PCIe Gen", `Gen ${ee.pcie_gen}`)}
            ${kve("DDR Field / ADC Cal", `${ee.ddr_type_speed_raw}  ·  ADC ${ee.adc_calibration}`)}
            ${ee.conf_data_version ? kve("Conf Data Version", ee.conf_data_version) : ""}
            ${ee.pldm_package_version ? kve("PLDM Pkg Version", ee.pldm_package_version) : ""}
            ${kve("Section 1 CRC-32", `${ee.section1_crc_ok ? "PASS" : "FAIL"}  (stored ${ee.section1_crc_stored} / calc ${ee.section1_crc_calc})`, ee.section1_crc_ok ? "ok" : "bad")}
            ${ee.section2_crc_ok != null ? kve("Section 2 CRC-32", `${ee.section2_crc_ok ? "PASS" : "FAIL"}  (stored ${ee.section2_crc_stored} / calc ${ee.section2_crc_calc})`, ee.section2_crc_ok ? "ok" : "bad") : ""}
          </div>
          <table class="data-table">
            <thead><tr><th>Block</th><th>Factory Base MAC</th><th class="num">Count</th></tr></thead>
            <tbody>${macRows || `<tr><td colspan="3">No MAC blocks recorded</td></tr>`}</tbody>
          </table>
        </fieldset>
      </div>`;
  }

  function renderFirmware(d) {
    const fw = d.firmware;
    const sec = d.security;
    const fdtRows = (fw.fdt_versions || []).map(p => `<tr><td>${esc(p.path)}/${esc(p.name)}</td><td>${esc(p.value)}</td></tr>`).join("");
    const pcrRows = (sec.pcrs_hex || []).map((h, i) => `<tr><td><strong>PCR[${i}]</strong></td><td class="mono-wrap">${esc(h)}</td></tr>`).join("");
    return `
      <fieldset class="cpuz-box">
        <legend>Firmware &amp; Host Driver Stack</legend>
        <div class="kv-grid">
          ${kve("Linux Driver (habanalabs)", fw.driver_ver)}
          ${kve("Preboot / BTL", fw.preboot_btl_ver)}
          ${kve("U-Boot", fw.uboot_ver)}
          ${kve("ARCMGMT / CpuCP", fw.armcp_ver)}
          ${kve("Firmware OS (Zephyr)", fw.fw_os_ver)}
          ${kve("ARCMGMT Linux Kernel", fw.armcp_kernel_ver)}
          ${kve("CPLD Version", `${fw.cpld_ver}  (ver=${fw.cpld_version_u32 ?? "-"}, timestamp=${fw.cpld_timestamp ?? "-"})`)}
          ${kve("VRM / Infineon FW", `${fw.vrm_ver}  (1st=${fw.infineon_ver ?? "-"}, 2nd=${fw.infineon_2nd_ver ?? "-"})`)}
          ${fw.thermal_ver ? kve("Thermal FW", fw.thermal_ver) : ""}
        </div>
      </fieldset>

      <fieldset class="cpuz-box">
        <legend>Hardware Security &amp; TPM 2.0 Attestation</legend>
        <div class="kv-grid" style="margin-bottom:8px">
          ${kve("Hardware Security", sec.security_enabled ? "ENABLED (Secure Boot / Hardware Root of Trust)" : "DISABLED", sec.security_enabled ? "ok" : "warn")}
          ${kve("Signed cpucp_info", sec.dev_signed_ok ? `Signed OK  (pub=${sec.dev_signed_pub_len}B · cert=${sec.dev_signed_cert_len}B · sig=${sec.dev_signed_sig_len}B)` : "Unavailable", sec.dev_signed_ok ? "ok" : "warn")}
          ${kve("TPM 2.0 Boot Quote", sec.attest_ok ? `${sec.attest_pcr_count} PCRs × ${sec.attest_pcr_len}B (SHA-${sec.attest_pcr_len * 8}) · quote=${sec.attest_quote_len}B · cert=${sec.attest_cert_len}B · sig=${sec.attest_sig_len}B` : "Unavailable", sec.attest_ok ? "ok" : "warn")}
        </div>
        ${pcrRows ? `<table class="data-table"><thead><tr><th style="width:90px">Register</th><th>SHA-${sec.attest_pcr_len * 8} Measurement Digest</th></tr></thead><tbody>${pcrRows}</tbody></table>` : ""}
      </fieldset>

      ${fdtRows ? `<fieldset class="cpuz-box">
        <legend>Firmware Passthrough FDT Version Tree (HL_PASSTHROUGH_VERSIONS)</legend>
        <table class="data-table"><thead><tr><th style="width:240px">Node / Property</th><th>Value</th></tr></thead><tbody>${fdtRows}</tbody></table>
      </fieldset>` : ""}`;
  }

  function renderPcieNet(d) {
    const pc = d.pcie;
    const net = d.network;
    const barRows = (pc.bars || []).map(b => `<tr>
      <td><strong>${esc(b.label)}</strong></td><td>${esc(b.start)}</td><td>${esc(b.end)}</td><td class="num">${fmtBytes(b.size)}</td><td>${esc(b.flags)}</td>
    </tr>`).join("");
    const cor = pc.aer_correctable?.TOTAL_ERR_COR ?? 0;
    const nf = pc.aer_nonfatal?.TOTAL_ERR_NONFATAL ?? 0;
    const fat = pc.aer_fatal?.TOTAL_ERR_FATAL ?? 0;
    const nonZeroAer = [
      ...Object.entries(pc.aer_correctable || {}).filter(([k,v]) => v > 0 && !k.startsWith("TOTAL")).map(([k,v]) => `COR:${k}=${v}`),
      ...Object.entries(pc.aer_nonfatal || {}).filter(([k,v]) => v > 0 && !k.startsWith("TOTAL")).map(([k,v]) => `NF:${k}=${v}`),
      ...Object.entries(pc.aer_fatal || {}).filter(([k,v]) => v > 0 && !k.startsWith("TOTAL")).map(([k,v]) => `FAT:${k}=${v}`),
    ];

    const nicCells = (net.ports || []).map(p => {
      const up = p.link_up === true;
      const role = p.external ? "EXT" : "INT";
      return `<div class="nic-cell ${up ? "up" : ""}">
        <div class="nic-top"><span>NIC ${String(p.port).padStart(2,"0")}</span><span>${up ? `<span class="badge green">UP</span>` : `<span class="badge muted">DOWN</span>`}</span></div>
        <div class="nic-sub">${role} · ${esc(p.link_qual || "-")} ${p.ib_rate ? "· " + esc(p.ib_rate.split(" ")[0] + "G") : ""}</div>
      </div>`;
    }).join("");

    return `
      <div class="grid-2">
        <fieldset class="cpuz-box">
          <legend>PCI Express Link &amp; Host Affinity</legend>
          <div class="kv-grid compact">
            ${kve("Current Link", `${pc.current_link_speed} ×${pc.current_link_width}`, pc.current_link_speed === pc.max_link_speed && pc.current_link_width === pc.max_link_width ? "ok" : "warn")}
            ${kve("Max Capable Link", `${pc.max_link_speed} ×${pc.max_link_width}`)}
            ${kve("Power State / ARI", `${pc.power_state}  ·  ARI: ${pc.ari_enabled}  ·  DMA: ${pc.dma_mask_bits}-bit`)}
            ${kve("NUMA / CPU Affinity", `NUMA ${pc.numa_node}  ·  CPUs ${pc.local_cpulist}`)}
            ${kve("Interrupts", `IRQ ${pc.irq}  ·  ${pc.msi_irq_count} MSI-X vectors`)}
            ${kve("Live Throughput", `RX ${pc.rx_throughput_kbps ?? "-"} KB/s  ·  TX ${pc.tx_throughput_kbps ?? "-"} KB/s  ·  Replays: ${pc.replay_cnt ?? "-"}`)}
            ${kve("AER Totals", `Correctable: ${cor}  ·  Non-Fatal: ${nf}  ·  Fatal: ${fat}`, (cor + nf + fat === 0) ? "ok" : "warn")}
            ${nonZeroAer.length ? kve("Non-Zero AER Fields", nonZeroAer.join(", "), "warn") : ""}
          </div>
        </fieldset>

        <fieldset class="cpuz-box">
          <legend>PCIe Memory BARs</legend>
          <table class="data-table">
            <thead><tr><th>BAR</th><th>Start</th><th>End</th><th class="num">Size</th><th>Flags</th></tr></thead>
            <tbody>${barRows || `<tr><td colspan="5">No BARs</td></tr>`}</tbody>
          </table>
        </fieldset>
      </div>

      <fieldset class="cpuz-box">
        <legend>InfiniBand / RoCE 24-Port Fabric (${net.ports_up}/${net.ports_total} UP)</legend>
        <div class="kv-grid" style="margin-bottom:10px">
          ${kve("IB Device / FW", `${net.ib_device_name || "N/A"}  ·  FW ${net.ib_fw_ver || "-"}`)}
          ${kve("Node / Sys GUID", `${net.node_guid || "-"}   /   ${net.sys_image_guid || "-"}`)}
          ${kve("Port Masks", `Enabled: ${net.ports_mask_hex || d.cores.nic_ports_mask}  ·  External: ${net.ext_ports_mask_hex || d.cores.nic_ports_external_mask}`)}
        </div>
        <div class="nic-grid">${nicCells}</div>
      </fieldset>`;
  }

  function renderHealth(d) {
    const h = d.health;
    const os = d.open_stats;
    const cs = h.cs_drops;
    const mp = d.module_params;
    const totalDrops = cs ? (cs.out_of_mem_total + cs.parsing_total + cs.queue_full_total + cs.dev_in_reset_total + cs.max_in_flight_total + cs.validation_total) : 0;

    return `
      <div class="grid-2">
        <fieldset class="cpuz-box">
          <legend>Lifecycle, Opens &amp; Time Sync</legend>
          <div class="kv-grid compact">
            ${kve("Hard / Soft Resets", `Hard: ${d.hard_reset_cnt ?? "-"}  ·  Soft: ${d.soft_reset_cnt ?? "-"}`)}
            ${kve("Compute Opens", os ? `${os.open_counter} total  ·  Last session: ${os.last_open_period_ms} ms` : "N/A")}
            ${kve("Active Context", os ? `Active: ${os.is_compute_ctx_active} · Releasing: ${os.compute_ctx_in_release} · Mapped: ${os.compute_ctx_has_mapped_resources}` : "N/A")}
            ${kve("Device Time", d.time_sync ? String(d.time_sync.device_time) : "N/A")}
            ${kve("Host Monotonic ns", d.time_sync ? String(d.time_sync.host_time_ns) : "N/A")}
            ${kve("Host TSC", d.time_sync ? String(d.time_sync.tsc_time) : "N/A")}
          </div>
        </fieldset>

        <fieldset class="cpuz-box">
          <legend>Captured Errors &amp; CS Drop Counters</legend>
          <div class="kv-grid compact">
            ${kve("CS Drops Total", cs ? `${totalDrops} (OOM:${cs.out_of_mem_total} Parse:${cs.parsing_total} QFull:${cs.queue_full_total} Rst:${cs.dev_in_reset_total} Flight:${cs.max_in_flight_total} Val:${cs.validation_total})` : "N/A", totalDrops === 0 ? "ok" : "warn")}
            ${kve("Last RAZWI", h.last_razwi || "None", h.last_razwi ? "bad" : "ok")}
            ${kve("Last Page Fault", h.last_page_fault || "None", h.last_page_fault ? "bad" : "ok")}
            ${kve("Last CS Timeout", h.last_cs_timeout || "None", h.last_cs_timeout ? "bad" : "ok")}
            ${kve("Last Undef Opcode", h.last_undef_opcode || "None", h.last_undef_opcode ? "bad" : "ok")}
            ${kve("Last HW / FW / Eng Err", `${h.last_hw_err || "None"} · ${h.last_fw_err || "None"} · ${h.last_engine_err || "None"}`)}
            ${kve("Non-Zero HW Events", (h.nonzero_hw_events || []).length ? h.nonzero_hw_events.map(e => `ev#${e.event_id}=${e.count}`).join(", ") : "0 events", (h.nonzero_hw_events || []).length === 0 ? "ok" : "warn")}
          </div>
        </fieldset>
      </div>

      ${mp ? `<fieldset class="cpuz-box">
        <legend>Kernel Driver Module Parameters (HL_INFO_MODULE_PARAMS)</legend>
        <div class="grid-2">
          <div class="kv-grid compact">
            ${kve("DRM Accel Subsystem", d.drm_accel_enabled ? "Enabled (/dev/accel)" : "Legacy (/dev/hl)")}
            ${kve("MMU / HugePage Opt", `MMU: ${mp.mmu_enable ? "ON" : "OFF"} · HugePage: ${mp.huge_page_opt ? "ON" : "OFF"} · Cache: ${mp.cache_enabled ? "ON" : "OFF"}`)}
            ${kve("HBM ECC / Scramblers", `ECC: ${mp.hbm_ecc ? "ON" : "OFF"} · DRAM: ${mp.dram_scrambler ? "ON" : "OFF"} · SRAM: ${mp.sram_scrambler ? "ON" : "OFF"}`)}
            ${kve("Security / Heartbeat", `Security: ${mp.security_enable ? "ON" : "OFF"} · Heartbeat: ${mp.heartbeat ? "ON" : "OFF"} · Page Scrub: ${mp.dram_page_scrub ? "ON" : "OFF"}`)}
          </div>
          <div class="kv-grid compact">
            ${kve("Reset Policy", `Lockup Reset: ${mp.reset_on_lockup ? "ON" : "OFF"} · Hard on FW Err: ${mp.hard_reset_on_fw_events ? "ON" : "OFF"} · Timeout: ${mp.timeout_locked_sec}s`)}
            ${kve("Clock Gating / AXI", `Clock Gating: ${mp.clock_gating ? "ON" : "OFF"} · AXI Drain: ${mp.axi_drain}`)}
            ${kve("NIC / FW Components", `NIC Lanes/Port: ${mp.nic_lanes_per_port} · FW Load Mask: ${mp.fw_loading}`)}
            ${kve("Driver Base Masks", `TPC ${mp.tpc_mask} · DEC ${mp.decoder_mask} · ROT ${mp.rotator_mask} · NIC ${mp.nic_ports_mask}`)}
          </div>
        </div>
      </fieldset>` : ""}`;
  }

  let lastViewKey = null;
  let isDraggingSelection = false;
  let deferredRender = false;
  const patchTemplate = document.createElement("template");

  function activeSelection() {
    const sel = window.getSelection ? window.getSelection() : null;
    return sel && !sel.isCollapsed ? sel : null;
  }

  function isSelected(sel, node) {
    if (!sel || !sel.containsNode) return false;
    try {
      return sel.containsNode(node, true);
    } catch (_) {
      return false;
    }
  }

  function setTextIfChanged(el, text, sel) {
    if (!el || el.textContent === text) return;
    if (isSelected(sel, el)) {
      deferredRender = true;
      return;
    }
    el.textContent = text;
  }

  function syncAttributes(curEl, nextEl) {
    // Remove stale attributes
    for (let i = curEl.attributes.length - 1; i >= 0; i--) {
      const name = curEl.attributes[i].name;
      if (!nextEl.hasAttribute(name)) {
        curEl.removeAttribute(name);
      }
    }
    // Set new or changed attributes only
    for (let i = 0; i < nextEl.attributes.length; i++) {
      const attr = nextEl.attributes[i];
      if (curEl.getAttribute(attr.name) !== attr.value) {
        curEl.setAttribute(attr.name, attr.value);
      }
    }
  }

  function patchChildren(curParent, nextParent, sel) {
    const curNodes = curParent.childNodes;
    const nextNodes = nextParent.childNodes;
    let i = 0;
    while (i < nextNodes.length) {
      const nextNode = nextNodes[i];
      const curNode = curNodes[i];
      if (!curNode) {
        curParent.appendChild(nextNode.cloneNode(true));
        i++;
        continue;
      }
      if (curNode.nodeType === 3 && nextNode.nodeType === 3) {
        if (curNode.nodeValue !== nextNode.nodeValue) {
          if (isSelected(sel, curNode)) {
            deferredRender = true;
          } else {
            curNode.nodeValue = nextNode.nodeValue;
          }
        }
      } else if (
        curNode.nodeType === 1 &&
        nextNode.nodeType === 1 &&
        curNode.tagName === nextNode.tagName
      ) {
        syncAttributes(curNode, nextNode);
        patchChildren(curNode, nextNode, sel);
      } else {
        if (isSelected(sel, curNode)) {
          deferredRender = true;
        } else {
          curParent.replaceChild(nextNode.cloneNode(true), curNode);
        }
      }
      i++;
    }
    while (curNodes.length > nextNodes.length) {
      const tail = curNodes[curNodes.length - 1];
      if (isSelected(sel, tail)) {
        deferredRender = true;
        break;
      }
      curParent.removeChild(tail);
    }
  }

  function updateTabContent(el, html, forceReplace, sel) {
    const viewKey = `${activeTab}:${activeDev}`;
    if (forceReplace || lastViewKey !== viewKey || el.childNodes.length === 0) {
      el.innerHTML = html;
      lastViewKey = viewKey;
      deferredRender = false;
      return;
    }
    patchTemplate.innerHTML = html;
    patchChildren(el, patchTemplate.content, sel);
  }

  function render(forceReplace = false) {
    if (!forceReplace && isDraggingSelection) {
      deferredRender = true;
      return;
    }
    const devs = snapshot.devices || [];
    if (activeDev >= devs.length) activeDev = 0;
    const sel = forceReplace ? null : activeSelection();

    setTextIfChanged(
      document.getElementById("host-meta"),
      `Host: ${snapshot.hostname} · Linux ${snapshot.kernel_release} · ${devs.length} unit${devs.length === 1 ? "" : "s"} · ${snapshot.timestamp_utc}`,
      sel
    );
    setTextIfChanged(
      document.getElementById("footer-left"),
      `GAUDI2-Z v${snapshot.version || "0.1.0"} · Non-exclusive control readout (${devs[activeDev]?.control_dev_path || "N/A"})`,
      sel
    );

    buildDeviceSelect(forceReplace);
    buildTabs();

    const el = document.getElementById("tab-content");
    if (activeTab === "fleet") {
      updateTabContent(el, renderFleet(), forceReplace, sel);
      return;
    }

    const d = devs[activeDev];
    if (!d) {
      updateTabContent(
        el,
        `<fieldset class="cpuz-box"><legend>No Device</legend>No Intel / Habana Gaudi accelerators found.</fieldset>`,
        forceReplace,
        sel
      );
      return;
    }

    const map = {
      asic: renderAsic,
      binning: renderBinning,
      clocks: renderClocks,
      memory: renderMemory,
      sensors: renderSensors,
      eeprom: renderEeprom,
      firmware: renderFirmware,
      pcienet: renderPcieNet,
      health: renderHealth,
    };
    updateTabContent(el, (map[activeTab] || renderAsic)(d), forceReplace, sel);
  }

  // Event delegation for Fleet rows (ignores drag-selections so users can copy table cells)
  const tabContentEl = document.getElementById("tab-content");
  tabContentEl.addEventListener("click", (e) => {
    if (activeTab !== "fleet") return;
    if (activeSelection()) return;
    const tr = e.target.closest("tr.clickable");
    if (!tr) return;
    activeDev = Number(tr.dataset.idx);
    activeTab = "asic";
    render(true);
  });
  const endDrag = () => {
    if (!isDraggingSelection) return;
    isDraggingSelection = false;
    if (deferredRender) {
      deferredRender = false;
      render(false);
    }
  };
  tabContentEl.addEventListener("mousedown", () => {
    isDraggingSelection = true;
  });
  window.addEventListener("mouseup", endDrag);
  window.addEventListener("blur", endDrag);
  window.addEventListener("pointercancel", endDrag);
  document.addEventListener("selectionchange", () => {
    if (deferredRender && !isDraggingSelection && !activeSelection()) {
      deferredRender = false;
      render(false);
    }
  });

  let refreshInFlight = false;
  async function refreshLive(forceFull = false) {
    if (refreshInFlight) return;
    refreshInFlight = true;
    const dot = document.getElementById("live-dot");
    const lbl = document.getElementById("live-label");
    try {
      const url = forceFull ? "/api/snapshot?full=1" : "/api/snapshot";
      const resp = await fetch(url, { cache: "no-store" });
      if (!resp.ok) throw new Error("HTTP " + resp.status);
      snapshot = await resp.json();
      dot.className = "dot live";
      lbl.textContent = "LIVE";
      render(false);
    } catch (e) {
      dot.className = "dot err";
      lbl.textContent = "ERR";
    } finally {
      refreshInFlight = false;
    }
  }

  function setupPolling() {
    if (pollTimer) clearInterval(pollTimer);
    const ms = Number(document.getElementById("poll-select").value);
    if (LIVE_MODE && ms > 0) {
      pollTimer = setInterval(() => refreshLive(false), ms);
    }
  }

  document.getElementById("dev-select").onchange = (e) => {
    activeDev = Number(e.target.value);
    if (activeTab === "fleet") activeTab = "asic";
    render(true);
  };
  document.getElementById("btn-theme").onclick = () => {
    document.body.classList.toggle("classic");
  };
  document.getElementById("btn-json").onclick = () => {
    const blob = new Blob([JSON.stringify(snapshot, null, 2)], { type: "application/json" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = `gaudi2-z-${snapshot.hostname || "host"}.json`;
    a.click();
    URL.revokeObjectURL(a.href);
  };

  if (LIVE_MODE) {
    document.getElementById("poll-select").style.display = "";
    document.getElementById("btn-refresh").style.display = "";
    document.getElementById("live-dot").className = "dot live";
    document.getElementById("live-label").textContent = "LIVE";
    document.getElementById("btn-refresh").onclick = () => refreshLive(true);
    document.getElementById("poll-select").onchange = setupPolling;
    setupPolling();
  }

  document.addEventListener("keydown", (e) => {
    if (e.target.tagName === "SELECT" || e.target.tagName === "INPUT") return;
    const hit = TABS.find(t => t.key === e.key);
    if (hit) { activeTab = hit.id; render(true); return; }
    const devs = snapshot.devices || [];
    if (e.key === "]" && devs.length > 1) { activeDev = (activeDev + 1) % devs.length; render(true); }
    if (e.key === "[" && devs.length > 1) { activeDev = (activeDev + devs.length - 1) % devs.length; render(true); }
    if (e.key === "r" && LIVE_MODE) { refreshLive(false); }
    if (e.key === "R" && LIVE_MODE) { refreshLive(true); }
  });

  render(true);
})();
</script>
</body>
</html>
"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_encoding_handles_partial_chunks() {
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
    }

    #[test]
    fn html_contains_initial_json_and_live_mode_flag() {
        let host = HostSnapshot {
            hostname: "test-host".into(),
            kernel_release: "6.8.0".into(),
            timestamp_utc: "2026-01-01 00:00:00 UTC".into(),
            devices: Vec::new(),
        };
        let static_html = render_cpuz_html(&host, false);
        assert!(static_html.contains("const LIVE_MODE = false;"));
        assert!(static_html.contains("\"hostname\": \"test-host\""));
        let live_html = render_cpuz_html(&host, true);
        assert!(live_html.contains("const LIVE_MODE = true;"));
        for page in [live_html, static_html] {
            assert!(page.contains(r#"rel="icon" type="image/png" href="data:image/png;base64,iVBOR"#));
            assert!(page.contains(r#"<img src="data:image/png;base64,iVBOR"#));
        }
    }
}
