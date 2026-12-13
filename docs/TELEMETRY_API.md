# Telemetry Sources & API Reference

**Gaudi2-Z** operates with zero third-party libraries and zero vendor SDK headers at compile time. All kernel UAPI structures are defined cleanly in [`src/uapi.rs`](../src/uapi.rs) with compile-time `size_of` and `offset_of!` assertions verified by `cargo test`.

---

## 1. Device Discovery (Multi-Unit)

[`src/discover.rs`](../src/discover.rs) enumerates every Habana/Intel Gaudi device on the host in deterministic index order:

1. **Modern Linux DRM accel class:** `/sys/class/accel/accel0..N` (verified by PCI vendor `0x1da3` or `habanalabs` driver symlink), paired with `/dev/accel/accel_controlD<N>`.
2. **Legacy habanalabs class fallback:** `/sys/class/habanalabs/hl0..N`, paired with `/dev/hl_controlD<N>`.

Devices are deduplicated by PCI Bus:Device.Function (`pci_addr`) and probed **in parallel** using `std::thread::scope` so multi-card OAM baseboards (4× / 8× HLS2/HL288) complete in ~1-card latency rather than serial `N×` latency.

---

## 2. Non-Exclusive `DRM_IOCTL_HL_INFO` Queries

All ioctls are issued on the non-exclusive control device using `DRM_IOCTL_HL_INFO` (`_IOWR('d', 0x40, struct hl_info_args)` = `0xc018_6440`):

| Opcode | Value | Telemetry Collected |
| :--- | :---: | :--- |
| `HL_INFO_HW_STAT` | `0` | Operational status (`Operational`, `In Reset`, `Malfunction`, etc.) |
| `HL_INFO_DRAM_USAGE` | `1` | Total user DRAM, current usage, free HBM |
| `HL_INFO_HW_IP_INFO` | `2` | Card name, PCI/revision IDs, module ID, server type, effective engine masks, SRAM base/size, Sync Manager SOB/Monitor/CQ ranges, PSOC PCI PLL parameters |
| `HL_INFO_DEVICE_UTILIZATION` | `3` | Live utilization percentage (100 ms sampling window) |
| `HL_INFO_HW_EVENTS_AGGREGATE` | `4` | Per-event-ID cumulative hardware event counters |
| `HL_INFO_CLK_RATE` | `5` | Current and max MME core clock (MHz) |
| `HL_INFO_RESET_COUNT` | `6` | Hard and soft reset counts |
| `HL_INFO_TIME_SYNC` | `7` | Host monotonic clock vs. device hardware clock |
| `HL_INFO_CS_COUNTERS` | `8` | Command-submission drop and error counters |
| `HL_INFO_PCI_COUNTERS` | `9` | Live PCIe RX/TX throughput (bytes/s) and replay counter |
| `HL_INFO_CLK_THROTTLE_REASON` | `10` | Active throttle bitmask and cumulative power/thermal throttle durations |
| `HL_INFO_SYNC_MANAGER` | `11` | Per-DCORE (`0..3`) Sync Manager SOB, Monitor, and CQ allocations |
| `HL_INFO_TOTAL_ENERGY` | `12` | Cumulative board energy consumption (mJ) |
| `HL_INFO_PLL_FREQUENCY` | `13` | All 12 hardware PLLs × 4 divider outputs (`CPU`, `PCI`, `SRAM`, `HBM`, `NIC`, `DMA`, `MESH`, `MME`, `TPC`, `IF`, `VID`, `MSS`) |
| `HL_INFO_POWER` | `14` | Current and peak board power draw (mW) |
| `HL_INFO_OPEN_STATS` | `15` | Compute/control FD open counts, last open timestamp, active compute FD status |
| `HL_INFO_HW_IDLE` | `20` | Idle state and bitmask of currently busy engines (decoded to all 79 Gaudi 2 engine names) |
| `HL_INFO_LAST_ERR_OPEN_DEV_TIME` | `27` | Captured last errors (`RAZWI`, page fault, CS timeout, undef opcode, HW/FW/engine errors) |
| `HL_INFO_PAGE_F_EVENT` / `DRAM_REPLACED_ROWS` / `DRAM_PENDING_ROWS` | `28–31` | HBM2E row replacement (RMA) history and pending row replacements |
| `HL_INFO_SECURED_ATTESTATION` | `32` | Live TPM 2.0 Quote & SHA-384 PCR boot measurement digests |
| `HL_INFO_FW_GENERIC_REQ` | `37` | Sub-ops: `0` = `HL_PASSTHROUGH_VERSIONS` (FDT), `4` = active P-State, `5` = supported P-States, `6` = min/max power limit constraints |
| `HL_INFO_DEV_SIGNED` | `40` | Live Root-of-Trust–signed `struct cpucp_info` (raw eFuse binning masks, security keys/SVN, CPLD/Infineon versions, PLL map) |
| `HL_INFO_MODULE_PARAMS` | `41` | Active kernel module parameters (MMU, huge pages, ECC, scramblers, security, reset policy, base masks) |
| `HL_INFO_HABANA_LINK_STATE` | `42` | Per-port (`0..23`) RoCE link up/down, open state, and signal quality |
| `HL_INFO_CONFIG_DRM_ACCEL_ENABLED` | `43` | Whether the driver is operating under Linux DRM Accel (`/dev/accel`) |

---

## 3. Additional Linux `sysfs` & Hardware Parsers

- **HWMON Sensors ([`src/sensors.rs`](../src/sensors.rs)):** Enumerates `/sys/class/accel/accelN/device/hwmon/hwmon*`. Supports `HL225` / `HL225B` labeled channel maps (22 temperatures, 33 voltages including 19 on-die PVT sensors and ADC 54V, 7 currents, and board power) with channel-count safety verification and generic fallback labels for other board variants. Filters sentinel readings (`-2147483`). Note that `habanalabs` reports `power1_input` in milliwatts (unlike standard Linux `hwmon` µW), which Gaudi2-Z cross-checks directly against `HL_INFO_POWER`.
- **Board EEPROM FRU ([`src/eeprom.rs`](../src/eeprom.rs)):** Parses raw `/sys/class/accel/accelN/device/eeprom` across Habana layout versions 1–7 (serial number, PCB/assembly revisions, HL product/rev, factory max power/frequency/PCIe gen, MAC address pools) and computes IEEE CRC-32 checksums over both 256-byte EEPROM sections.
- **Flattened Device Tree ([`src/fdt.rs`](../src/fdt.rs)):** Zero-dependency FDT (`0xd00dfeed`) parser decoding all version properties from `HL_PASSTHROUGH_VERSIONS`.
- **PCIe & InfiniBand ([`src/discover.rs`](../src/discover.rs)):** Reads link speed/width, BAR0/BAR2/BAR4 from `resource`, AER counters (`aer_dev_correctable`, `aer_dev_nonfatal`, `aer_dev_fatal`), NUMA/CPU affinity, MSI-X vector count, and `/infiniband/hbl_*/` node GUIDs and per-port link rates.

---

## 4. Caching Behavior in Live Modes (`--web` / `--tui`)

TPM signing (`HL_INFO_DEV_SIGNED` + `HL_INFO_SECURED_ATTESTATION`) dominates single-snapshot latency (~2–3 seconds per card). Because EEPROM FRU, eFuse binning, TPM boot PCRs, and FDT component versions are immutable between hard resets, `BootCache` caches those four fields per `(pci_bdf, hard_reset_cnt)`:

- Live polling re-queries all dynamic sensors, clocks, PLLs, power, utilization, HBM free/used, PCIe counters, 24 RoCE links, and health/events every tick.
- If `hard_reset_cnt` increments on any unit, its cached boot-immutable entry is invalidated automatically.
- Requesting `/api/snapshot?full=1`, clicking **↻ Refresh** in the web UI, or pressing `R` in the TUI clears the cache and performs a full re-attestation.

---

## 5. JSON Output Shape

`gaudi2-z --json` and `GET /api/snapshot` return a top-level object:

```json
{
  "tool": "gaudi2-z",
  "version": "0.1.0",
  "hostname": "...",
  "kernel_release": "...",
  "timestamp_utc": "YYYY-MM-DD HH:MM:SS UTC",
  "device_count": 1,
  "devices": [
    {
      "index": 0,
      "accel_name": "accel0",
      "pci_bdf": "0000:4c:00.0",
      "card_name": "HL225",
      "binning": { "verdict": "...", "raw_from_cpucp": true, "any_primary_core_binned": false, ... },
      "cores": { ... },
      "plls": [ ... ],
      "memory": { ... },
      "sensors": { ... },
      "eeprom": { ... },
      "firmware": { ... },
      "security": { "pcrs_hex": [ ... ], ... },
      "pcie": { ... },
      "network": { "ports": [ ... ], ... },
      "health": { ... }
    }
  ]
}
```
