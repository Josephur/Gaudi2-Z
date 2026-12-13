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
import json
import re
import shutil
import subprocess
import sys
import tempfile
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
    args = parser.parse_args()

    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="gaudi2z-shots-") as tmp:
        tmp_path = Path(tmp)
        html_dir = Path(args.html_dir) if args.html_dir else tmp_path
        html_dir.mkdir(parents=True, exist_ok=True)

        if args.input:
            base_html = Path(args.input).read_text(encoding="utf-8")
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
