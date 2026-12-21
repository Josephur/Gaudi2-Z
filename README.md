# Gaudi2-Z

[![CI](https://github.com/Josephur/Gaudi2-Z/actions/workflows/ci.yml/badge.svg)](https://github.com/Josephur/Gaudi2-Z/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

**Gaudi2-Z** is a standalone, zero-dependency **CPU/GPU-Z Style** hardware, silicon-binning, sensor, firmware, PCIe, and RoCE network inspector for **Intel / Habana Gaudi 2** accelerators (`HL-225`, `HL-225B`, `HL-205`, `HL-2080`).

It ships as a **single standalone binary** combining:
- a **structured CLI** (`--plain`, `--tab`, `--json`),
- an **interactive tabbed TUI** (`--tui`, default on a TTY),
- an **offline single-file HTML snapshot** generator (`--html`), and
- a **built-in live Web UI** (`--web`) with selection-preserving DOM patching, Dark + Classic Light themes, and a live JSON API.

**Zero vendor SDK headers and zero Cargo crate dependencies** are required to build — everything talks directly to the Linux kernel's `habanalabs` control device (`/dev/accel/accel_controlD*` or legacy `/dev/hl_controlD*`) plus `sysfs` / `hwmon` / `eeprom` / `infiniband`.

---

## Screenshots

### ASIC Overview (Dark Theme)

![Gaudi2-Z ASIC Overview](docs/screenshots/asic-dark.png)

### Silicon Binning & Physical 4-DCORE Die Map

![Gaudi2-Z Silicon Binning and Physical Die Map](docs/screenshots/binning-die.png)

### Multi-Unit Fleet Overview (Classic Light Theme)

![Gaudi2-Z Multi-Unit Fleet Overview in Classic Light Theme](docs/screenshots/fleet-classic.png)

<details>
<summary><strong>More screenshots: Clocks &amp; PLLs, Sensors &amp; Power (22 temps / 33 voltages / 7 currents), PCIe &amp; 24-Port RoCE Matrix</strong></summary>

#### Clocks & All 12 Hardware PLL Domains
![Gaudi2-Z Clocks and 12 Hardware PLLs](docs/screenshots/clocks-plls.png)

#### Sensors, Thermal Headroom, Voltage Rails & On-Die PVT Monitors
![Gaudi2-Z Sensors and Power Telemetry](docs/screenshots/sensors-power.png)

#### PCIe Link / BARs / AER & 24-Port RoCE Fabric Matrix
![Gaudi2-Z PCIe and 24-Port RoCE Matrix](docs/screenshots/pcie-roce.png)

</details>

### Interactive Terminal UI (`--tui`)

![Gaudi2-Z Interactive TUI](docs/screenshots/tui-binning.png)

---

## Highlights

- **Non-exclusive & workload-safe:** Reads exclusively through the non-exclusive control node (`/dev/accel/accel_controlD*` or `/dev/hl_controlD*`) and read-only `sysfs`. Safe to run alongside active training or inference workloads owning `/dev/accel/accelN`.
- **Multi-unit native:** Automatically discovers every Gaudi device on the host (single PCIe/OAM cards up to 4× / 8× OAM HLS2/HL288 baseboards), probes all cards in parallel (`std::thread::scope`), and provides a **Fleet Overview** comparison tab plus instant unit switching across CLI, TUI, HTML, and Web UI.
- **True silicon binning & spare visibility:** Queries live cryptographically signed `struct cpucp_info` (`HL_INFO_DEV_SIGNED`) to reveal raw eFuse binning masks (`tpc_binning_mask`, `decoder_binning_mask`, `mme_binning_mask`, `dram_binning_mask`, `edma_binning_mask`, `xbar_binning_mask`, `sram_binning`, `rot_binning_mask`, `memory_repair_flag`) side-by-side with effective driver masks and a visual 4-DCORE physical die map. See [`docs/BINNING.md`](docs/BINNING.md).
- **Selection-preserving live Web UI:** Live auto-refresh performs surgical in-place DOM diffing so unchanged text nodes (Fuse IDs, TPM SHA-384 PCRs, serial numbers, MAC addresses, masks, BARs) are never redrawn, and actively selected text is protected while you copy.
- **Fast live polling:** Boot-immutable telemetry (TPM 2.0 PCR quote, signed `cpucp_info`, EEPROM FRU, FDT version tree) is cached per `(pci_bdf, hard_reset_cnt)` during `--web` and `--tui` sessions so live clocks, power, sensors, HBM, NICs, and health update smoothly without repeating slow TPM signing (`R` in TUI or `Refresh` / `/api/snapshot?full=1` forces full re-attestation).

---

## The 10 Inspector Sections

| Tab | Name | What It Shows |
| :---: | :--- | :--- |
| `[0]` | **Fleet** | Multi-Gaudi side-by-side table: unit index, PCI BDF, card SKU, OAM module ID, status, max die temp, live power, MME clock, utilization, free HBM, RoCE links up, and binning verdict |
| `[1]` | **ASIC** | Model & stepping, PCI vendor/device/subsys IDs, server topology (`HLS2`, `HL288`, etc.), silicon fuse ID, interposer/substrate revision, compute topology, live operating point |
| `[2]` | **Binning & Die** | Raw eFuse binning masks (`HL_INFO_DEV_SIGNED`) vs effective driver masks (`HL_INFO_HW_IP_INFO`), overall die verdict, and physical 25-TPC / 4-MME / 8-EDMA / 6-HBM / 10-VDEC / 4-XBAR / 2-ROT die map |
| `[3]` | **Clocks & PLLs** | All 12 hardware PLLs × 4 divider outputs (`CPU`, `PCI`, `SRAM`, `HBM`, `NIC`, `DMA`, `MESH`, `MME`, `TPC`, `IF`, `VID`, `MSS`), PSOC PCI PLL (`NR`/`NF`/`OD`/`DIV`), active & supported P-States, power/thermal clock throttling counters |
| `[4]` | **Memory & HBM** | HBM2E total / user / reserved / free capacity, page geometry, DMMU base VA, 48 MiB on-die SRAM, ECC & scrambler status, HBM row replacement (RMA) history, per-DCORE Sync Manager SOB / Monitor / CQ allocations |
| `[5]` | **Sensors & Power** | Live & peak power draw, configurable min/max power cap, cumulative energy, all 22 temperatures (peak/crit/offset), all 33 voltage rails (board rails + 19 on-die PVT monitors), all 7 current rails |
| `[6]` | **Board & EEPROM** | Decoded Habana EEPROM FRU (layout v1–v7), production serial, PCB & assembly revisions, factory power/clock/PCIe limits, IEEE CRC-32 verification of both 256-byte sections, factory MAC address pools |
| `[7]` | **Firmware & Sec** | Kernel driver, Preboot, U-Boot, ARCMGMT/CpuCP, Zephyr FW OS, CPLD, VRM/Infineon versions, full `HL_PASSTHROUGH_VERSIONS` Flattened Device Tree, security config/keys/SVN, and live TPM 2.0 SHA-384 PCR boot measurements |
| `[8]` | **PCIe & RoCE** | Current vs max PCIe link speed/width, NUMA node & local CPU affinity, MSI-X vector count, live RX/TX throughput & replay counters, BAR0/BAR2/BAR4 addresses, AER counters, InfiniBand GUIDs, and 24-port RoCE link matrix |
| `[9]` | **Health & Driver** | Reset counters, open/FD stats, host↔device time sync, CS drop stats, captured last errors (`RAZWI`, page fault, CS timeout, undef opcode, HW/FW/engine errors), non-zero aggregate HW events, kernel driver module parameters |

---

## Optional hardware report

Sharing is **off by default**. The first interactive TUI or loopback Web UI session with a supported Gaudi 2 card may offer a report. Accepting the default, pressing Esc, closing the dialog, waiting two minutes or choosing **No thanks** sends nothing. A private, empty marker in `$XDG_STATE_HOME/gaudi2-z` (default `~/.local/state/gaudi2-z`) prevents automatic reminders across interfaces, upgrades and failed sends. It is scoped to the Unix account running the inspector and the machine. Accounts that share a service also share its decision. Deleting the marker permits another prompt.

To open the report manually, open **Feedback** in the local Web UI, press **f** in the TUI or run `gaudi2-z --feedback` in an interactive terminal. The report always covers every supported Gaudi 2 card on the host, even when `--device` or the card selector narrows the view, and the dialog lists each card's values before you decide. Only **Send once** or **y** in the terminal authorizes the displayed values. The choice never enables ongoing collection. If any card changes before sending, the whole report is discarded. Plain text commands, pipes, JSON, offline HTML and network-bound Web UIs cannot submit feedback.

After confirmation the client uses `/usr/bin/curl` to send one HTTPS POST per card to `https://gaudi2-z.stack-tech.net/api/v1/reports`. It never follows redirects or retries, and it stops at the first failure and says how many reports were confirmed. If curl is unavailable the inspector still works. A typical per-card report looks like this.

```json
{"model":"HL-225","tpc_spare_in_use":"no","decoder_spare_in_use":"no"}
```

The model must be HL-225, HL-225B, HL-205 or HL-2080. Spare use is yes, no or unknown. No hostnames, serial numbers, fuse IDs, raw masks, addresses or telemetry snapshots go in the report. Cloudflare sees the connecting IP during delivery. The collector stores grouped counts. The public page counts voluntary reports, which can include repeats from the same board.

## Quick Start

### Download Prebuilt Binary

Grab the latest standalone static Linux x86_64 binary (works on any distro with no glibc or SDK dependency) or source zip from the [**Releases page**](https://github.com/Josephur/Gaudi2-Z/releases/latest):

```bash
curl -LO https://github.com/Josephur/Gaudi2-Z/releases/latest/download/gaudi2-z-linux-x86_64-static
chmod +x gaudi2-z-linux-x86_64-static
./gaudi2-z-linux-x86_64-static
```

### Build from Source

Requires Rust 1.87+ (Edition 2024). Zero crates are downloaded and no Habana SDK packages are needed:

```bash
git clone https://github.com/Josephur/Gaudi2-Z.git
cd Gaudi2-Z
cargo build --release
```

The standalone binary is produced at `./target/release/gaudi2-z`.

### Usage

```bash
# Interactive tabbed terminal UI (default when attached to a TTY)
./target/release/gaudi2-z

# Full structured CLI report across all Gaudi units
./target/release/gaudi2-z --plain

# Inspect a single section (fleet, asic, binning, clocks, memory, sensors, eeprom, firmware, pcie, health)
./target/release/gaudi2-z --tab binning

# Built-in live Web UI (default: http://127.0.0.1:8085/)
./target/release/gaudi2-z --web

# Listen on all interfaces for remote LAN access
./target/release/gaudi2-z --web --bind 0.0.0.0:8085

# Export a self-contained offline HTML report (zero external assets)
./target/release/gaudi2-z --html gaudi2-report.html

# Machine-readable JSON (all units or filter by index, accel name, or PCI BDF)
./target/release/gaudi2-z --json
./target/release/gaudi2-z --device 0000:4c:00.0 --json
./target/release/gaudi2-z -d 0 --tab clocks
```

### Interactive Controls

| Mode | Keys / Controls |
| :--- | :--- |
| **TUI (`--tui`)** | `0`–`9` or `←`/`→`/`Tab` switch tabs · `[`/`]` or `p`/`n` switch cards · `↑`/`↓`/`PgUp`/`PgDn` scroll · `r` fast live refresh · `R` full refresh + TPM re-attestation · `a` toggle 2s auto-refresh · `q` quit |
| **Web (`--web` / `--html`)** | `0`–`9` switch tabs · `[`/`]` switch cards · `r` fast live refresh · `R` / `↻ Refresh` full refresh + TPM re-attestation · `Theme` toggle Dark / Classic Light · `Save JSON` export snapshot |

### Built-in HTTP Endpoints (`--web`)

| Endpoint | Description |
| :--- | :--- |
| `GET /` | Live web interface (auto-refreshing, dark + classic light theme) |
| `GET /api/snapshot` | Live JSON snapshot for all discovered units (uses boot-immutable cache for fast polling) |
| `GET /api/snapshot?full=1` | Forces a full fresh probe including TPM 2.0 attestation, signed `cpucp_info`, EEPROM, and FDT |
| `GET /api/snapshot?device=<SEL>` | Filters by unit index (`0`), accel name (`accel0`), or PCI BDF (`0000:4c:00.0` / `4c:00.0`) |
| `GET /api/health` | Lightweight liveness check (`{"ok":true,"tool":"gaudi2-z"}`) |

---

## Understanding Binning Masks at a Glance

Gaudi 2 silicon ships with built-in redundant spares on die (e.g., **25 physical TPCs** for 24 logical active cores, and **10 physical VDECs** for 9 active decoders). On a **100% clean die with zero defective primary cores**, the raw eFuse binning masks report the default parked spare bits as masked:

- `tpc_binning_mask = 0x01000000` → bit `24` (`DCORE0_TPC6` redundant spare) parked by default; primary TPCs `0..23` are all healthy.
- `decoder_binning_mask = 0x00000200` → bit `9` (`PCIE_VDEC1` redundant spare) parked by default; primary VDECs `0..8` are all healthy.
- `mme_binning_mask = 0x0`, `dram_binning_mask = 0x0`, `edma_binning_mask = 0x0`, `xbar_binning_mask = 0x0`, `sram_binning = 0x0`, `rot_binning_mask = 0x0`.

If any primary bit (`0..23` for TPC, `0..8` for VDEC) is set while the spare bit is clear, firmware swapped the defective primary engine for the on-die spare at boot. Gaudi2-Z decodes and visualizes all of these states automatically — see [`docs/BINNING.md`](docs/BINNING.md) for the complete architecture and bit reference.

---

## Requirements & Permissions

- **OS / Driver:** Linux with the `habanalabs` kernel driver loaded (modern `/dev/accel/accel_controlD*` or legacy `/dev/hl_controlD*`).
- **Permissions:** Normal non-root users can run `gaudi2-z` directly as long as `/dev/accel/accel_controlD*` (typically mode `0666`) and `/sys/class/accel/accel*` are readable. If control ioctls cannot be opened, `gaudi2-z` degrades gracefully to `sysfs`, `hwmon`, `eeprom`, and `infiniband` telemetry and flags the access notice clearly.
- **Offline development & testing:** `cargo test` and `cargo clippy --all-targets -- -D warnings` run completely offline with zero accelerator hardware attached.

---

## Documentation

- [`docs/BINNING.md`](docs/BINNING.md) — Gaudi 2 silicon binning, spare substitution, firmware vs. driver mask precedence, and physical die layout
- [`docs/TELEMETRY_API.md`](docs/TELEMETRY_API.md) — Kernel `DRM_IOCTL_HL_INFO` opcodes, `struct cpucp_info`, EEPROM FRU/CRC-32 format, FDT version tree, `hwmon` mapping, and JSON/HTTP API details

## Regenerating Release Screenshots

Before tagging a release, regenerate all sanitized Web UI and interactive TUI screenshots (automatically stripping production serial numbers and site-local hostnames, capturing a live PTY frame from `gaudi2-z --tui`, with built-in leak verification):

```bash
# Live capture (6 Web UI tabs + interactive TUI) -> docs/screenshots/
python3 scripts/generate-screenshots.py --redact-fuse --redact-macs

# Or from an existing `gaudi2-z --html` snapshot (with optional MAC/fuse redaction or custom TUI tab):
python3 scripts/generate-screenshots.py --input snapshot.html --tui-tab binning --redact-macs --redact-fuse

# Or emit sanitized HTML views only (for external headless rendering):
python3 scripts/generate-screenshots.py --html-only --html-dir /tmp/gaudi2z-shots
```

---

## License

Dual-licensed under either of:

- [MIT License](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

at your option.
