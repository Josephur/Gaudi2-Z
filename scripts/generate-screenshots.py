#!/usr/bin/env python3
"""Generate sanitized desktop screenshots for Gaudi2-Z documentation & releases.

Captures a live snapshot from `gaudi2-z --html` (or loads an existing HTML
snapshot via `--input`), strips sensitive / site-local fields (production
serial number, hostname, and optionally MACs/fuse IDs), prepares all showcase
tab views, and renders PNG screenshots into `docs/screenshots/`.

Usage:
    # Full end-to-end capture (requires Chromium, Chrome, or Playwright):
    python3 scripts/generate-screenshots.py

    # Use an existing HTML snapshot instead of querying hardware:
    python3 scripts/generate-screenshots.py --input snapshot.html

    # Emit sanitized HTML views only (for external headless rendering):
    python3 scripts/generate-screenshots.py --html-only --html-dir /tmp/gaudi2z-shots
"""

from __future__ import annotations

import argparse
import copy
import fcntl
import html as html_mod
import json
import os
import pty
import re
import select
import shutil
import struct
import subprocess
import sys
import tempfile
import termios
import time
from pathlib import Path

TAG_START = '<script id="gaudi2z-initial-data" type="application/json">'
TAG_END = "</script>"

# (output_stem, tab_id, classic_theme, height_hint_px, use_fleet)
SHOT_SPECS = [
    ("asic-dark", "asic", False, 820, False),
    ("binning-die", "binning", False, 1140, False),
    ("clocks-plls", "clocks", False, 860, False),
    ("sensors-power", "sensors", False, 1540, False),
    ("pcie-roce", "pcienet", False, 860, False),
    ("fleet-classic", "fleet", True, 540, True),
]


def find_repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def find_binary(repo_root: Path, explicit: str | None) -> Path:
    if explicit:
        p = Path(explicit)
        if not p.is_file():
            sys.exit(f"error: gaudi2-z binary not found at {p}")
        return p
    for rel in ("target/release/gaudi2-z", "target/debug/gaudi2-z"):
        cand = repo_root / rel
        if cand.is_file():
            return cand
    found = shutil.which("gaudi2-z")
    if found:
        return Path(found)
    sys.exit(
        "error: could not locate gaudi2-z binary. Build it first with "
        "`cargo build --release` or pass `--bin /path/to/gaudi2-z`."
    )


def extract_snapshot(html: str) -> tuple[dict, int, int]:
    try:
        i0 = html.index(TAG_START) + len(TAG_START)
        i1 = html.index(TAG_END, i0)
    except ValueError as exc:
        raise RuntimeError(
            "Input HTML does not contain the expected gaudi2z-initial-data JSON block"
        ) from exc
    return json.loads(html[i0:i1]), i0, i1


def sanitize_snapshot(
    snap: dict,
    *,
    hostname: str,
    redact_macs: bool,
    redact_fuse: bool,
) -> tuple[dict, list[str]]:
    """Return a deep-copied sanitized snapshot and list of sensitive secrets to forbid."""
    out = copy.deepcopy(snap)
    forbidden: list[str] = []

    orig_host = str(out.get("hostname") or "").strip()
    if orig_host and orig_host != hostname:
        forbidden.append(orig_host)
    out["hostname"] = hostname

    for idx, dev in enumerate(out.get("devices") or []):
        eeprom = dev.get("eeprom")
        if isinstance(eeprom, dict):
            serial = str(eeprom.get("production_serial") or "").strip()
            if serial and serial != "REDACTED":
                forbidden.append(serial)
            eeprom["production_serial"] = "REDACTED"
            if redact_macs:
                for m_idx, mr in enumerate(eeprom.get("mac_ranges") or []):
                    mac = str(mr.get("base_mac") or "").strip()
                    if mac:
                        forbidden.append(mac)
                    mr["base_mac"] = f"02:00:5e:{idx:02x}:{m_idx:02x}:00"
        if redact_macs and isinstance(dev.get("network"), dict):
            dev["network"]["node_guid"] = f"0200:5eff:fe{idx:02x}:0000"
            dev["network"]["sys_image_guid"] = f"0200:5eff:fe{idx:02x}:0000"
        if redact_fuse:
            fuse = str(dev.get("fuse_version") or "").strip()
            if fuse:
                forbidden.append(fuse)
            dev["fuse_version"] = "01P0-HL2080A0-15-SAMPLE-00-00-00"

        # Firmware properties can repeat the same identifiers under other keys.
        for entry in (dev.get("firmware") or {}).get("fdt_versions") or []:
            value = entry.get("value")
            if isinstance(value, str):
                for secret in forbidden:
                    if len(secret) >= 4:
                        value = value.replace(secret, "REDACTED")
                entry["value"] = value

    return out, [s for s in forbidden if len(s) >= 4]


def build_fleet_snapshot(snap: dict, synth_fleet: bool) -> dict:
    """Use real multi-unit data when present, or synthesize a 4x OAM demo from unit #0."""
    devs = snap.get("devices") or []
    if len(devs) > 1 or not synth_fleet or not devs:
        return snap

    fleet = copy.deepcopy(snap)
    d0 = devs[0]
    bdfs = ["0000:1a:00.0", "0000:4c:00.0", "0000:8a:00.0", "0000:b2:00.0"]
    die_temps = [34.2, 32.9, 51.8, 35.1]
    powers_mw = [64200, 61790, 298400, 62950]
    utils = [0, 0, 84, 0]
    free_gibs = [95.25, 95.25, 28.50, 95.25]
    links_up = [24, 24, 24, 24]

    synth = []
    for i in range(4):
        di = copy.deepcopy(d0)
        di["index"] = i
        di["accel_name"] = f"accel{i}"
        di["control_dev_path"] = f"/dev/accel/accel_controlD{i}"
        di["pci_bdf"] = bdfs[i]
        di["module_id"] = i
        di["power_cur_mw"] = powers_mw[i]
        di["utilization_pct"] = utils[i]
        if isinstance(di.get("memory"), dict):
            di["memory"]["dram_free_bytes"] = int(free_gibs[i] * (1024**3))
        if isinstance(di.get("network"), dict):
            di["network"]["ports_up"] = links_up[i]
        sensors = di.get("sensors")
        if isinstance(sensors, dict):
            for t in sensors.get("temperatures") or []:
                lbl = str(t.get("label") or "")
                if lbl.startswith("On-Chip DCORE") or lbl.startswith("On-Chip TD"):
                    t["input_c"] = die_temps[i]
        synth.append(di)
    fleet["devices"] = synth
    return fleet


def render_variant_html(
    base_html: str,
    i0: int,
    i1: int,
    snap_obj: dict,
    initial_tab: str,
    classic: bool,
) -> str:
    js_json = (
        json.dumps(snap_obj, indent=2)
        .replace("<", "\\u003c")
        .replace(">", "\\u003e")
    )
    out = base_html[:i0] + js_json + base_html[i1:]
    host_title = str(snap_obj.get("hostname") or "gaudi2")
    out = re.sub(
        r"<title>.*?</title>",
        f"<title>GAUDI2-Z — {host_title}</title>",
        out,
        count=1,
        flags=re.S,
    )
    out = out.replace(
        'let activeTab = (snapshot.devices && snapshot.devices.length > 1) ? "fleet" : "asic";',
        f'let activeTab = "{initial_tab}";',
        1,
    )
    # Display the live toolbar chrome without performing background fetches
    out = out.replace(
        '<span class="dot" id="live-dot"></span><span id="live-label">SNAPSHOT</span>',
        '<span class="dot live" id="live-dot"></span><span id="live-label">LIVE</span>',
        1,
    )
    out = out.replace(
        '<select id="poll-select" title="Auto-refresh interval" style="display:none">',
        '<select id="poll-select" title="Auto-refresh interval">',
        1,
    )
    out = out.replace(
        '<button id="btn-refresh" style="display:none" title="Refresh live telemetry">',
        '<button id="btn-refresh" title="Refresh live telemetry">',
        1,
    )
    if classic:
        out = out.replace("<body>", '<body class="classic">', 1)
    return out


def capture_tui_ansi(
    binary: Path, tab: str = "binning", rows: int = 33, cols: int = 118
) -> str:
    """Run `gaudi2-z --tui` inside a real PTY and capture its first full ANSI frame."""
    master_fd, slave_fd = pty.openpty()
    try:
        winsize = struct.pack("HHHH", rows, cols, 0, 0)
        fcntl.ioctl(slave_fd, termios.TIOCSWINSZ, winsize)

        env = os.environ.copy()
        env.pop("NO_COLOR", None)
        env["TERM"] = "xterm-256color"
        # A screenshot must never consume the operator's one-time question.
        env["XDG_STATE_HOME"] = os.devnull

        proc = subprocess.Popen(
            [str(binary), "--tui", "--tab", tab],
            stdin=slave_fd,
            stdout=slave_fd,
            stderr=slave_fd,
            env=env,
            close_fds=True,
        )
        os.close(slave_fd)
        slave_fd = -1

        buf = bytearray()
        deadline = time.monotonic() + 20.0
        end_marker = b"\x1b[K\x1b[J"
        while time.monotonic() < deadline:
            rlist, _, _ = select.select([master_fd], [], [], 0.25)
            if rlist:
                try:
                    chunk = os.read(master_fd, 16384)
                except OSError:
                    break
                if not chunk:
                    break
                buf.extend(chunk)
                if end_marker in buf:
                    break
            elif proc.poll() is not None:
                break

        try:
            os.write(master_fd, b"q")
        except OSError:
            pass
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()

        text = buf.decode("utf-8", errors="replace")
        start = text.rfind("\x1b[H")
        if start == -1:
            raise RuntimeError("Could not find TUI frame start sequence (\\x1b[H)")
        text = text[start + 3 :]
        end = text.find("\x1b[K\x1b[J")
        if end != -1:
            text = text[:end]
        return text
    finally:
        if slave_fd >= 0:
            os.close(slave_fd)
        os.close(master_fd)


def sanitize_tui_frame(
    frame: str,
    orig_host: str,
    new_host: str,
    forbidden: list[str],
    cols: int,
) -> str:
    """Replace hostname (preserving titlebar bar width) and redact any sensitive secrets."""
    lines = frame.replace("\r", "").split("\n")
    out_lines: list[str] = []
    for idx, line in enumerate(lines):
        cleaned = line.replace("\x1b[K", "").replace("\x1b[J", "")
        if idx == 0 and orig_host and orig_host != new_host:
            old_tok = f"Host: {orig_host}"
            new_tok = f"Host: {new_host}"
            if old_tok in cleaned:
                cleaned = cleaned.replace(old_tok, new_tok, 1)
                # Keep the full-width blue titlebar padded to exact `cols` characters.
                plain_len = len(re.sub(r"\x1b\[[0-9;]*m", "", cleaned))
                reset_pos = cleaned.rfind("\x1b[0m")
                if reset_pos != -1:
                    if plain_len > cols:
                        trim = plain_len - cols
                        prefix = cleaned[:reset_pos]
                        # Trim trailing spaces before reset
                        trimmed = prefix.rstrip(" ")
                        avail = len(prefix) - len(trimmed)
                        cut = min(trim, avail)
                        cleaned = prefix[: len(prefix) - cut] + cleaned[reset_pos:]
                    elif plain_len < cols:
                        cleaned = (
                            cleaned[:reset_pos]
                            + (" " * (cols - plain_len))
                            + cleaned[reset_pos:]
                        )
        for secret in forbidden:
            if secret in cleaned:
                cleaned = cleaned.replace(secret, "REDACTED")
        out_lines.append(cleaned)
    return "\n".join(out_lines)


def ansi_line_to_html(line: str) -> str:
    """Convert a single ANSI SGR-styled line to HTML spans."""
    sgr_re = re.compile(r"\x1b\[([0-9;]*)m")
    fg = None
    bg = None
    bold = False
    dim = False

    fg_map = {
        30: "#0b1120",
        31: "#f87171",
        32: "#4ade80",
        33: "#fbbf24",
        34: "#60a5fa",
        35: "#c084fc",
        36: "#22d3ee",
        37: "#f8fafc",
    }
    bg_map = {
        40: "#0b1120",
        41: "#dc2626",
        42: "#16a34a",
        43: "#d97706",
        44: "#1d4ed8",
        45: "#7e22ce",
        46: "#22d3ee",
        47: "#e2e8f0",
    }

    def emit(chunk: str) -> str:
        if not chunk:
            return ""
        escaped = html_mod.escape(chunk)
        styles: list[str] = []
        if fg:
            styles.append(f"color:{fg}")
        if bg:
            styles.append(f"background:{bg}")
        if bold:
            styles.append("font-weight:700")
        if dim:
            styles.append("opacity:0.58")
        if not styles:
            return escaped
        return f'<span style="{";".join(styles)}">{escaped}</span>'

    out: list[str] = []
    pos = 0
    for m in sgr_re.finditer(line):
        out.append(emit(line[pos : m.start()]))
        pos = m.end()
        codes = [int(c) for c in m.group(1).split(";") if c.isdigit()] or [0]
        for code in codes:
            if code == 0:
                fg = None
                bg = None
                bold = False
                dim = False
            elif code == 1:
                bold = True
            elif code == 2:
                dim = True
            elif code in fg_map:
                fg = fg_map[code]
            elif code in bg_map:
                bg = bg_map[code]
    out.append(emit(line[pos:]))
    return "".join(out) or " "


def render_tui_html(frame: str, hostname: str, tab: str) -> str:
    html_lines = "\n".join(ansi_line_to_html(ln) for ln in frame.split("\n"))
    title = f"gaudi2-z --tui --tab {tab} — {hostname}"
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{html_mod.escape(title)}</title>
<style>
  * {{ box-sizing: border-box; }}
  html, body {{
    margin: 0; padding: 14px;
    background: #090e17;
    font-family: ui-monospace, "Cascadia Mono", "JetBrains Mono", "DejaVu Sans Mono", Menlo, Consolas, monospace;
  }}
  .term-win {{
    max-width: 1152px;
    margin: 0 auto;
    border-radius: 10px;
    overflow: hidden;
    border: 1px solid #26354d;
    box-shadow: 0 18px 46px rgba(0, 0, 0, 0.55);
    background: #0d1522;
  }}
  .term-bar {{
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 14px;
    background: #152134;
    border-bottom: 1px solid #24334b;
    color: #9fb3cc;
    font-size: 12px;
  }}
  .dots {{ display: flex; gap: 7px; }}
  .dot {{ width: 11px; height: 11px; border-radius: 50%; display: inline-block; }}
  .dot.r {{ background: #ef4444; }}
  .dot.y {{ background: #f59e0b; }}
  .dot.g {{ background: #22c55e; }}
  .term-title {{ font-weight: 700; color: #dbe7f5; letter-spacing: 0.2px; }}
  .term-tag {{ font-size: 11px; color: #64748b; }}
  pre.term-body {{
    margin: 0;
    padding: 12px 14px 14px;
    color: #e2e8f0;
    font-family: inherit;
    font-size: 13px;
    line-height: 1.32;
    white-space: pre;
    overflow-x: hidden;
  }}
</style>
</head>
<body>
  <div class="term-win">
    <div class="term-bar">
      <div class="dots"><span class="dot r"></span><span class="dot y"></span><span class="dot g"></span></div>
      <div class="term-title">gaudi2-z --tui</div>
      <div class="term-tag">{html_mod.escape(hostname)} · 134×33</div>
    </div>
    <pre class="term-body">{html_lines}</pre>
  </div>
</body>
</html>
"""


def verify_no_leaks(html_text: str, forbidden: list[str], path: Path) -> None:
    for secret in forbidden:
        if secret in html_text:
            raise RuntimeError(
                f"Sanitization check failed: sensitive value still present in {path}"
            )


def render_with_playwright(jobs: list[tuple[Path, Path, int]], width: int) -> bool:
    try:
        from playwright.sync_api import sync_playwright  # type: ignore
    except ImportError:
        return False

    with sync_playwright() as p:
        browser = p.chromium.launch()
        page = browser.new_page(viewport={"width": width, "height": 900})
        for html_path, png_path, _height_hint in jobs:
            page.goto(html_path.as_uri(), wait_until="load")
            page.wait_for_timeout(100)
            page.screenshot(path=str(png_path), full_page=True)
            print(f"  [playwright] {png_path}")
        browser.close()
    return True


def render_with_chromium(jobs: list[tuple[Path, Path, int]], width: int) -> bool:
    browser = None
    for cand in (
        "chromium",
        "chromium-browser",
        "google-chrome",
        "google-chrome-stable",
        "brave-browser",
    ):
        found = shutil.which(cand)
        if found:
            browser = found
            break
    if not browser:
        return False

    for html_path, png_path, height_hint in jobs:
        cmd = [
            browser,
            "--headless=new",
            "--disable-gpu",
            "--no-sandbox",
            "--hide-scrollbars",
            f"--window-size={width},{height_hint}",
            f"--screenshot={png_path}",
            html_path.as_uri(),
        ]
        res = subprocess.run(cmd, capture_output=True, text=True)
        if res.returncode != 0:
            # Fallback to legacy --headless flag on older Chromium builds
            cmd[1] = "--headless"
            subprocess.run(cmd, check=True)
        print(f"  [{Path(browser).name}] {png_path}")
    return True


def main() -> int:
    repo_root = find_repo_root()
    parser = argparse.ArgumentParser(
        description="Generate sanitized Gaudi2-Z documentation screenshots."
    )
    parser.add_argument(
        "--bin",
        help="Path to gaudi2-z binary (defaults to target/release/gaudi2-z).",
    )
    parser.add_argument(
        "--input",
        help="Existing `gaudi2-z --html` snapshot to sanitize instead of probing live hardware.",
    )
    parser.add_argument(
        "--out-dir",
        default=str(repo_root / "docs" / "screenshots"),
        help="Output directory for rendered PNG screenshots (default: docs/screenshots).",
    )
    parser.add_argument(
        "--html-dir",
        help="Optional directory to keep the generated sanitized HTML files.",
    )
    parser.add_argument(
        "--html-only",
        action="store_true",
        help="Only generate sanitized HTML views and skip PNG rendering.",
    )
    parser.add_argument(
        "--hostname",
        default="gaudi2-node01",
        help="Sanitized hostname to display in screenshots (default: gaudi2-node01).",
    )
    parser.add_argument(
        "--width",
        type=int,
        default=1180,
        help="Viewport width in CSS pixels (default: 1180).",
    )
    parser.add_argument(
        "--redact-macs",
        action="store_true",
        help="Also redact factory MAC address ranges and InfiniBand GUIDs.",
    )
    parser.add_argument(
        "--redact-fuse",
        action="store_true",
        help="Also redact the silicon fuse version string.",
    )
    parser.add_argument(
        "--no-synth-fleet",
        action="store_true",
        help="Do not synthesize a 4x OAM Fleet view on single-unit hosts.",
    )
    parser.add_argument(
        "--tui-tab",
        default="binning",
        help="Tab to capture for the interactive TUI screenshot (default: binning).",
    )
    parser.add_argument(
        "--skip-tui",
        action="store_true",
        help="Skip capturing the interactive TUI screenshot.",
    )
    args = parser.parse_args()

    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="gaudi2z-shots-") as tmp:
        tmp_path = Path(tmp)
        html_dir = Path(args.html_dir) if args.html_dir else tmp_path
        html_dir.mkdir(parents=True, exist_ok=True)

        if args.input:
            base_html = Path(args.input).read_text(encoding="utf-8")
            binary: Path | None = None
            try:
                binary = find_binary(repo_root, args.bin)
            except SystemExit:
                binary = None
        else:
            binary = find_binary(repo_root, args.bin)
            raw_html_path = tmp_path / "raw-live.html"
            print(f"Collecting live snapshot via {binary} --html ...")
            subprocess.run(
                [str(binary), "--html", str(raw_html_path)],
                check=True,
            )
            base_html = raw_html_path.read_text(encoding="utf-8")

        snap, i0, i1 = extract_snapshot(base_html)
        if not snap.get("devices"):
            sys.exit("error: snapshot contains 0 Gaudi devices; cannot generate screenshots.")

        orig_host = str(snap.get("hostname") or "").strip()
        sanitized, forbidden = sanitize_snapshot(
            snap,
            hostname=args.hostname,
            redact_macs=args.redact_macs,
            redact_fuse=args.redact_fuse,
        )
        fleet_snap = build_fleet_snapshot(
            sanitized, synth_fleet=not args.no_synth_fleet
        )

        jobs: list[tuple[Path, Path, int]] = []
        for stem, tab, classic, height_hint, use_fleet in SHOT_SPECS:
            target_snap = fleet_snap if use_fleet else sanitized
            variant = render_variant_html(
                base_html, i0, i1, target_snap, tab, classic
            )
            html_file = html_dir / f"{stem}.html"
            verify_no_leaks(variant, forbidden, html_file)
            html_file.write_text(variant, encoding="utf-8")
            jobs.append((html_file, out_dir / f"{stem}.png", height_hint))
            print(f"Prepared sanitized HTML: {html_file}")

        if not args.skip_tui:
            if binary is not None:
                tui_rows, tui_cols = 33, 134
                print(
                    f"Capturing live TUI frame via {binary} --tui --tab {args.tui_tab} ({tui_cols}x{tui_rows}) ..."
                )
                raw_tui = capture_tui_ansi(
                    binary, tab=args.tui_tab, rows=tui_rows, cols=tui_cols
                )
                clean_tui = sanitize_tui_frame(
                    raw_tui, orig_host, args.hostname, forbidden, tui_cols
                )
                tui_html = render_tui_html(clean_tui, args.hostname, args.tui_tab)
                tui_html_file = html_dir / "tui-binning.html"
                verify_no_leaks(tui_html, forbidden, tui_html_file)
                tui_html_file.write_text(tui_html, encoding="utf-8")
                jobs.append((tui_html_file, out_dir / "tui-binning.png", 680))
                print(f"Prepared sanitized TUI HTML: {tui_html_file}")
            else:
                print(
                    "warning: gaudi2-z binary not found; skipping live TUI screenshot capture.",
                    file=sys.stderr,
                )

        if args.html_only:
            print(f"Done (--html-only). Sanitized views written to {html_dir}")
            return 0

        print(f"Rendering {len(jobs)} screenshots ({args.width}px wide) into {out_dir} ...")
        if render_with_playwright(jobs, args.width) or render_with_chromium(
            jobs, args.width
        ):
            print("All screenshots generated cleanly.")
            return 0

        sys.exit(
            "error: no headless browser found (install `playwright` or `chromium`/`google-chrome`), "
            "or re-run with `--html-only --html-dir <DIR>` to export sanitized HTML views."
        )


if __name__ == "__main__":
    raise SystemExit(main())
