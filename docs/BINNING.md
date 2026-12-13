# Gaudi 2 Silicon Binning & Redundancy Reference

This document explains how Intel / Habana Gaudi 2 (`HL-2080` / `HL-225` / `HL-205`) performs hardware core binning and spare substitution, why effective driver masks alone do not always tell the full story, and how **Gaudi2-Z** recovers the ground-truth eFuse binning state.

---

## 1. Firmware vs. Driver Mask Authority

On Gaudi 2, hardware isolation and spare substitution are enforced by **firmware during boot**, not by the host kernel driver:

```text
Factory eFuses
   │
   ▼
Preboot / U-Boot (ARC/ARM firmware)
   │  • Reads fused defect bits
   │  • Clock/reset-isolates bad engines in hardware
   │  • Enables on-die redundant spares when substituting a bad primary
   │  • Publishes final masks in struct cpucp_info
   ▼
CpuCP / ARCMGMT runtime firmware
   │  • Serves signed cpucp_info (HL_INFO_DEV_SIGNED)
   ▼
Linux habanalabs kernel driver
      • Copies firmware masks into device state
      • Applies optional module-parameter restrictions (can only hide further,
        never re-enable firmware-isolated silicon)
      • Exposes effective masks via HL_INFO_HW_IP_INFO
```

**Key takeaway:** The host driver cannot un-bin a core that Preboot/U-Boot isolated in hardware. Driver module parameters (`tpc_mask`, `decoder_mask`, etc.) can only narrow software visibility further.

---

## 2. Why `HL_INFO_DEV_SIGNED` Matters

The standard `HL_INFO_HW_IP_INFO` ioctl exposes **effective enabled masks** (`tpc_enabled_mask_ext`, `decoder_enabled_mask`, `edma_enabled_mask`, etc.). While useful, an effective mask alone does not include:
- `mme_binning_mask` (per-MME EU slice binning — 32 active + 1 redundant slice per MME)
- `dram_binning_mask` (per-HBM stack binning)
- `xbar_binning_mask` (inter-DCORE crossbar binning)
- `sram_binning` (on-die SRAM binning)
- `memory_repair_flag` (hard/soft repair indicator)

**Gaudi2-Z** queries `HL_INFO_DEV_SIGNED` (ioctl op `40`), which returns a live Root-of-Trust–signed `struct cpucp_info` directly from CpuCP firmware containing all raw eFuse-derived binning fields alongside the effective `HL_INFO_HW_IP_INFO` masks.

---

## 3. Physical Silicon Layout & Spare Architecture

Gaudi 2 is organized into **4 DCOREs** (`DCORE0`..`DCORE3`) plus PCIe/media subsystems:

| Subsystem | Physical Count | Logical Nominal | Redundant Spare | Clean-Die Raw Mask | Bit Meaning (`1` = masked/parked) |
| :--- | :---: | :---: | :--- | :---: | :--- |
| **TPC (SIMD)** | 25 | 24 | `TPC24` (`DCORE0_TPC6`, bit `24`) | `0x01000000` | Bits `0..23` = primary TPCs across DCORE0–3 (6 per DCORE); bit `24` = spare |
| **VDEC (Video)** | 10 | 9 | `VDEC9` (`PCIE_VDEC1`, bit `9`) | `0x00000200` | Bits `0..7` = DCORE VDECs (2/DCORE), bit `8` = `PCIE_VDEC0`, bit `9` = spare |
| **MME (Matrix)** | 4 cores (33 EU slices/core) | 4 cores (32 slices/core) | EU slice `32` per MME | `0x00000000` | Encoded EU-slice binning bits per MME core |
| **HBM2E Stacks** | 6 stacks (16 GiB each) | 6 (96 GiB) | None (harvested SKU uses fewer stacks) | `0x00` | 1 bit per HBM stack (`0..5`); a set bit lowers total HBM below 96 GiB |
| **EDMA** | 8 | 8 | None | `0x00` | Bits `0..7` (2 EDMA engines per DCORE) |
| **XBAR** | 4 | 4 | None | `0x00` | Bits `0..3` (4 crossbar edges) |
| **Rotators** | 2 | 2 | None | `0x00000000` | Bits `0..1` (`ROT0`, `ROT1`) |
| **On-Die SRAM** | 48 MiB | 48 MiB | None | `0x00` | Non-zero indicates SRAM binning |

---

## 4. Interpreting Gaudi2-Z Die Map States

Gaudi2-Z classifies every physical unit into one of five states:

| State | TUI / CLI | Meaning |
| :--- | :---: | :--- |
| **ACTIVE** | `■` | Primary hardware unit enabled and functional |
| **SPARE-PARKED** | `◇` | Redundant spare (`TPC24` or `VDEC9`) parked because all primary units are healthy |
| **SPARE-ACTIVE** | `◆` | Redundant spare promoted into active service to replace a binned primary unit |
| **BINNED** | `✖` | Primary hardware unit fused off / isolated by firmware |
| **DISABLED** | `·` | Unit disabled in effective driver mask (e.g., via module parameters) despite not being fused off |

### Example Cases

1. **Clean Die (Full Nominal Silicon):**
   - `tpc_binning_mask = 0x01000000`, `tpc_enabled_mask = 0x00ffffff` → 24/24 primary TPCs active, spare `TPC24` parked (`◇`).
   - `decoder_binning_mask = 0x00000200`, `decoder_enabled_mask = 0x000001ff` → 9/9 primary VDECs active, spare `VDEC9` parked (`◇`).
   - Verdict: **`CLEAN DIE — No primary cores binned or swapped (only default redundant spares parked)`**.

2. **Single-Core Binned + Spare Substituted (Full Effective Compute):**
   - Example: `tpc_binning_mask = 0x00000008` (primary `TPC3` fused off, bit `24` clear), `tpc_enabled_mask = 0x01fffff7`.
   - Still exposes **24 active TPCs**, with `TPC3` marked `BINNED` (`✖`) and `TPC24` marked `SPARE-ACTIVE` (`◆`).
   - Verdict reports the exact substituted primary core(s).

3. **Harvested / Reduced-Core Die:**
   - Multiple primary TPCs, an HBM stack (`dram_binning_mask != 0`), EDMAs, or MME cores fused off.
   - Verdict highlights every affected subsystem and effective compute/memory capacity.
