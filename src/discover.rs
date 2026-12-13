//! Multi-device Gaudi 2 discovery and non-exclusive live telemetry collection.
//!
//! Discovers all Habana / Intel Gaudi devices across `/sys/class/accel/accel*`
//! and legacy `/sys/class/habanalabs/hl*`, pairing each card with its non-exclusive
//! control character device (`/dev/accel/accel_controlD*` or `/dev/hl_controlD*`).

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::eeprom::{EepromInfo, parse_eeprom};
use crate::fdt::{FdtProperty, parse_fdt_properties};
use crate::model::*;
use crate::sensors::collect_hwmon;
use crate::uapi::*;

const HABANA_VENDOR_ID: u16 = 0x1da3;

/// Per-card cache of boot-immutable hardware telemetry (EEPROM, TPM 2.0 PCR
/// attestation, signed `struct cpucp_info` eFuse binning, and FDT version tree).
///
/// Keyed by PCI BDF and invalidated automatically if `hard_reset_cnt` changes,
/// allowing live `--web` / `--tui` refreshes to update clocks, power, sensors,
/// HBM, NICs, and health in ~120 ms instead of waiting ~3 s/card on TPM signing.
#[derive(Default)]
pub struct BootCache {
    inner: Mutex<HashMap<String, CachedBootData>>,
}

impl BootCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.clear();
        }
    }

    fn get(&self, bdf: &str, reset_cnt: Option<u32>) -> Option<CachedBootData> {
        let g = self.inner.lock().ok()?;
        let entry = g.get(bdf)?;
        if entry.hard_reset_cnt == reset_cnt {
            Some(entry.clone())
        } else {
            None
        }
    }

    fn put(&self, bdf: String, data: CachedBootData) {
        if let Ok(mut g) = self.inner.lock() {
            g.insert(bdf, data);
        }
    }
}

#[derive(Clone, Default)]
struct CachedBootData {
    hard_reset_cnt: Option<u32>,
    eeprom: Option<EepromInfo>,
    dev_signed: Option<CachedDevSigned>,
    attest: Option<CachedAttest>,
    fdt_versions: Vec<FdtProperty>,
}

#[derive(Clone, Default)]
struct CachedDevSigned {
    pub_len: u16,
    cert_len: u16,
    sig_len: u8,
    card_name: String,
    fuse_version: String,
    card_type: Option<u32>,
    card_location: Option<u32>,
    interposer_version: Option<u8>,
    substrate_version: Option<u8>,
    eq_health_check_supported: Option<bool>,
    cpld_version_u32: Option<u32>,
    cpld_timestamp: Option<u32>,
    infineon_ver: Option<u32>,
    infineon_2nd_ver: Option<u32>,
    fw_os_ver: String,
    armcp_kernel_ver: String,
    cpucp_sec_cfg: Option<u8>,
    cpucp_keys_num: Option<u8>,
    cpucp_revoked_keys: Option<u8>,
    cpucp_min_svn: Option<u8>,
    pll_map_hex: Option<String>,
    cpucp_active_sensor_count: Option<usize>,
    cpucp_dram_size: u64,
    tpc_bin: Option<u64>,
    dec_bin: Option<u64>,
    mme_bin: Option<u64>,
    rot_bin: Option<u32>,
    edma_bin: Option<u8>,
    dram_bin: Option<u8>,
    xbar_bin: Option<u8>,
    sram_bin: Option<u8>,
    mem_repair: Option<u8>,
}

#[derive(Clone, Default)]
struct CachedAttest {
    pcr_count: u8,
    pcr_len: u8,
    quote_len: u16,
    pub_len: u16,
    cert_len: u16,
    sig_len: u8,
    pcrs_hex: Vec<String>,
}

#[derive(Debug, Clone)]
struct DiscoveredCandidate {
    index: u32,
    accel_name: String,
    sysfs_dev_dir: PathBuf,
    control_dev_path: PathBuf,
    pci_bdf: String,
}

fn read_trim(path: &Path) -> String {
    fs::read_to_string(path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn parse_hex_u16(s: &str) -> u16 {
    let clean = s.trim().trim_start_matches("0x").trim_start_matches("0X");
    u16::from_str_radix(clean, 16).unwrap_or(0)
}

fn parse_hex_u8(s: &str) -> u8 {
    let clean = s.trim().trim_start_matches("0x").trim_start_matches("0X");
    u8::from_str_radix(clean, 16).unwrap_or(0)
}

fn parse_trailing_u32(name: &str, prefix: &str) -> Option<u32> {
    name.strip_prefix(prefix)?.parse::<u32>().ok()
}

fn format_utc_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Civil date conversion (Howard Hinnant algorithm) — zero external dependencies.
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02} UTC")
}

fn discover_candidates() -> Vec<DiscoveredCandidate> {
    let mut found = Vec::new();
    let mut seen_bdfs = BTreeSet::new();

    // 1. Modern DRM accel class: /sys/class/accel/accelN
    if let Ok(entries) = fs::read_dir("/sys/class/accel") {
        let mut names: Vec<(u32, String, PathBuf)> = entries
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                let idx = parse_trailing_u32(&name, "accel")?;
                Some((idx, name, e.path()))
            })
            .collect();
        names.sort_by_key(|(idx, _, _)| *idx);

        for (idx, name, class_path) in names {
            let dev_dir = class_path.join("device");
            if !dev_dir.exists() {
                continue;
            }
            let vendor = parse_hex_u16(&read_trim(&dev_dir.join("vendor")));
            let driver_link = fs::read_link(dev_dir.join("driver"))
                .ok()
                .and_then(|p| p.file_name().map(|f| f.to_string_lossy().to_string()))
                .unwrap_or_default();
            if vendor != HABANA_VENDOR_ID && driver_link != "habanalabs" {
                continue;
            }
            let pci_bdf = read_trim(&dev_dir.join("pci_addr"));
            let bdf = if pci_bdf.is_empty() {
                fs::canonicalize(&dev_dir)
                    .ok()
                    .and_then(|p| p.file_name().map(|f| f.to_string_lossy().to_string()))
                    .unwrap_or_else(|| format!("accel{idx}"))
            } else {
                pci_bdf
            };
            if !seen_bdfs.insert(bdf.clone()) {
                continue;
            }
            let ctrl = PathBuf::from(format!("/dev/accel/accel_controlD{idx}"));
            let ctrl_fallback = PathBuf::from(format!("/dev/hl_controlD{idx}"));
            let control_dev_path = if ctrl.exists() { ctrl } else { ctrl_fallback };
            found.push(DiscoveredCandidate {
                index: idx,
                accel_name: name,
                sysfs_dev_dir: dev_dir,
                control_dev_path,
                pci_bdf: bdf,
            });
        }
    }

    // 2. Legacy /sys/class/habanalabs/hlN fallback (older drivers without CONFIG_DRM_ACCEL)
    if let Ok(entries) = fs::read_dir("/sys/class/habanalabs") {
        let mut names: Vec<(u32, String, PathBuf)> = entries
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                let idx = parse_trailing_u32(&name, "hl")?;
                Some((idx, name, e.path()))
            })
            .collect();
        names.sort_by_key(|(idx, _, _)| *idx);

        for (idx, name, class_path) in names {
            let dev_dir = class_path.join("device");
            if !dev_dir.exists() {
                continue;
            }
            let pci_bdf = read_trim(&dev_dir.join("pci_addr"));
            let bdf = if pci_bdf.is_empty() {
                fs::canonicalize(&dev_dir)
                    .ok()
                    .and_then(|p| p.file_name().map(|f| f.to_string_lossy().to_string()))
                    .unwrap_or_else(|| format!("hl{idx}"))
            } else {
                pci_bdf
            };
            if !seen_bdfs.insert(bdf.clone()) {
                continue;
            }
            let control_dev_path = PathBuf::from(format!("/dev/hl_controlD{idx}"));
            found.push(DiscoveredCandidate {
                index: idx,
                accel_name: name,
                sysfs_dev_dir: dev_dir,
                control_dev_path,
                pci_bdf: bdf,
            });
        }
    }

    found.sort_by_key(|c| c.index);
    found
}

fn parse_aer_file(path: &Path) -> Vec<(String, u64)> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if let (Some(k), Some(v)) = (parts.next(), parts.next())
            && let Ok(n) = v.parse::<u64>()
        {
            out.push((k.to_string(), n));
        }
    }
    out
}

fn parse_pci_bars(dev_dir: &Path) -> Vec<PciBar> {
    let Ok(text) = fs::read_to_string(dev_dir.join("resource")) else {
        return Vec::new();
    };
    let mut bars = Vec::new();
    for (idx, line) in text.lines().enumerate().take(6) {
        let mut parts = line.split_whitespace();
        let (Some(s), Some(e), Some(f)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let start = u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(0);
        let end = u64::from_str_radix(e.trim_start_matches("0x"), 16).unwrap_or(0);
        let flags = u64::from_str_radix(f.trim_start_matches("0x"), 16).unwrap_or(0);
        if start == 0 && end == 0 {
            continue;
        }
        let size = end.saturating_sub(start).saturating_add(1);
        let label = match idx {
            0 => "BAR0 (CFG / SRAM)".into(),
            2 => "BAR2 (MSI-X)".into(),
            4 => "BAR4 (HBM / DRAM)".into(),
            _ => format!("BAR{idx}"),
        };
        bars.push(PciBar {
            index: idx,
            start,
            end,
            size,
            flags,
            label,
        });
    }
    bars
}

fn collect_infiniband(dev_dir: &Path, net: &mut NetworkInfo) {
    let ib_root = dev_dir.join("infiniband");
    let Ok(entries) = fs::read_dir(&ib_root) else {
        return;
    };
    let Some(ib_dir) = entries.filter_map(|e| e.ok()).map(|e| e.path()).find(|p| p.is_dir()) else {
        return;
    };

    net.ib_device_name = ib_dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    net.node_guid = read_trim(&ib_dir.join("node_guid"));
    net.sys_image_guid = read_trim(&ib_dir.join("sys_image_guid"));
    net.ib_fw_ver = read_trim(&ib_dir.join("fw_ver"));
    net.ports_mask_hex = read_trim(&ib_dir.join("ports_mask"));
    net.ext_ports_mask_hex = read_trim(&ib_dir.join("ext_ports_mask"));

    let ports_dir = ib_dir.join("ports");
    for p in &mut net.ports {
        // InfiniBand port numbers are 1-based (`ports/1` .. `ports/24`).
        let pdir = ports_dir.join(format!("{}", p.port + 1));
        if pdir.is_dir() {
            p.ib_state = read_trim(&pdir.join("state"));
            p.ib_phys_state = read_trim(&pdir.join("phys_state"));
            p.ib_rate = read_trim(&pdir.join("rate"));
            p.ib_link_layer = read_trim(&pdir.join("link_layer"));
        }
    }
}

fn collect_device(cand: &DiscoveredCandidate, cache: Option<&BootCache>) -> DeviceSnapshot {
    let dev_dir = &cand.sysfs_dev_dir;

    let mut snap = DeviceSnapshot {
        index: cand.index,
        accel_name: cand.accel_name.clone(),
        control_dev_path: cand.control_dev_path.to_string_lossy().to_string(),
        sysfs_path: dev_dir.to_string_lossy().to_string(),
        pci_bdf: cand.pci_bdf.clone(),
        vendor_id: parse_hex_u16(&read_trim(&dev_dir.join("vendor"))),
        device_id: parse_hex_u16(&read_trim(&dev_dir.join("device"))),
        subsys_vendor_id: parse_hex_u16(&read_trim(&dev_dir.join("subsystem_vendor"))),
        subsys_device_id: parse_hex_u16(&read_trim(&dev_dir.join("subsystem_device"))),
        revision_id: parse_hex_u8(&read_trim(&dev_dir.join("revision"))),
        device_type_sysfs: read_trim(&dev_dir.join("device_type")),
        fuse_version: read_trim(&dev_dir.join("fuse_ver")),
        status_sysfs: read_trim(&dev_dir.join("status")),
        module_id: read_trim(&dev_dir.join("module_id")).parse::<u32>().ok(),
        hard_reset_cnt: read_trim(&dev_dir.join("hard_reset_cnt")).parse::<u32>().ok(),
        clk_cur_mhz: read_trim(&dev_dir.join("clk_cur_freq_mhz")).parse::<u32>().ok(),
        clk_max_mhz: read_trim(&dev_dir.join("clk_max_freq_mhz")).parse::<u32>().ok(),
        power_max_cap_mw: read_trim(&dev_dir.join("max_power")).parse::<u64>().ok(),
        ..Default::default()
    };

    snap.security.security_enabled = read_trim(&dev_dir.join("security_enabled")) == "1";

    // Firmware sysfs strings
    snap.firmware.driver_ver = read_trim(&dev_dir.join("driver_ver"));
    snap.firmware.preboot_btl_ver = read_trim(&dev_dir.join("preboot_btl_ver"));
    snap.firmware.uboot_ver = read_trim(&dev_dir.join("uboot_ver"));
    snap.firmware.armcp_ver = read_trim(&dev_dir.join("armcp_ver"));
    snap.firmware.armcp_kernel_ver = read_trim(&dev_dir.join("armcp_kernel_ver"));
    snap.firmware.fw_os_ver = read_trim(&dev_dir.join("fw_os_ver"));
    snap.firmware.cpld_ver_sysfs = read_trim(&dev_dir.join("cpld_ver"));
    snap.firmware.vrm_ver_sysfs = read_trim(&dev_dir.join("vrm_ver"));
    snap.firmware.thermal_ver = read_trim(&dev_dir.join("thermal_ver"));

    // PCIe sysfs
    snap.pcie.current_link_speed = read_trim(&dev_dir.join("current_link_speed"));
    snap.pcie.current_link_width = read_trim(&dev_dir.join("current_link_width"));
    snap.pcie.max_link_speed = read_trim(&dev_dir.join("max_link_speed"));
    snap.pcie.max_link_width = read_trim(&dev_dir.join("max_link_width"));
    snap.pcie.power_state = read_trim(&dev_dir.join("power_state"));
    snap.pcie.numa_node = read_trim(&dev_dir.join("numa_node"));
    snap.pcie.local_cpulist = read_trim(&dev_dir.join("local_cpulist"));
    snap.pcie.irq = read_trim(&dev_dir.join("irq"));
    snap.pcie.dma_mask_bits = read_trim(&dev_dir.join("dma_mask_bits"));
    snap.pcie.ari_enabled = read_trim(&dev_dir.join("ari_enabled"));
    snap.pcie.msi_irq_count = fs::read_dir(dev_dir.join("msi_irqs"))
        .map(|d| d.count())
        .unwrap_or(0);
    snap.pcie.bars = parse_pci_bars(dev_dir);
    snap.pcie.aer_correctable = parse_aer_file(&dev_dir.join("aer_dev_correctable"));
    snap.pcie.aer_nonfatal = parse_aer_file(&dev_dir.join("aer_dev_nonfatal"));
    snap.pcie.aer_fatal = parse_aer_file(&dev_dir.join("aer_dev_fatal"));

    let cached_boot = cache.and_then(|c| c.get(&cand.pci_bdf, snap.hard_reset_cnt));

    // EEPROM binary (immutable hardware FRU)
    if let Some(ref cb) = cached_boot {
        snap.eeprom = cb.eeprom.clone();
    } else if let Ok(bytes) = fs::read(dev_dir.join("eeprom")) {
        snap.eeprom = parse_eeprom(&bytes);
    }

    // HWMON sensors
    snap.hwmon = collect_hwmon(dev_dir);

    // Raw binning values to populate from HL_INFO_DEV_SIGNED
    let mut tpc_bin = None;
    let mut dec_bin = None;
    let mut mme_bin = None;
    let mut rot_bin = None;
    let mut edma_bin = None;
    let mut dram_bin = None;
    let mut xbar_bin = None;
    let mut sram_bin = None;
    let mut mem_repair = None;
    let mut cpucp_dram_size: u64 = 0;

    // Non-exclusive control device ioctls
    match ControlDevice::open(&cand.control_dev_path) {
        Ok(ctrl) => {
            if let Ok(ip) = ctrl.info_struct::<HlInfoHwIpInfo>(HL_INFO_HW_IP_INFO, 0) {
                snap.card_name = cstr_from_bytes(&ip.card_name);
                if ip.device_id != 0 {
                    snap.device_id = ip.device_id as u16;
                }
                snap.revision_id = ip.revision_id;
                snap.module_id = Some(ip.module_id);
                snap.server_type = Some(ip.server_type);
                snap.interposer_version = Some(ip.interposer_version);
                snap.substrate_version = Some(ip.substrate_version);
                snap.mme_master_slave_mode = Some(ip.mme_master_slave_mode != 0);
                snap.odp_supported = Some(ip.odp_supported != 0);
                snap.security.security_enabled = ip.security_enabled != 0;
                snap.firmware.cpld_version_u32 = Some(ip.cpld_version);
                if snap.firmware.armcp_ver.is_empty() {
                    snap.firmware.armcp_ver = cstr_from_bytes(&ip.cpucp_version);
                }

                snap.psoc_pci_pll = Some(PciPllParams {
                    nr: ip.psoc_pci_pll_nr,
                    nf: ip.psoc_pci_pll_nf,
                    od: ip.psoc_pci_pll_od,
                    div_factor: ip.psoc_pci_pll_div_factor,
                });

                snap.cores = CoreSummary {
                    tpc_enabled_mask: ip.tpc_enabled_mask_ext,
                    mme_enabled_mask: ip.mme_enabled_mask,
                    edma_enabled_mask: ip.edma_enabled_mask,
                    decoder_enabled_mask: ip.decoder_enabled_mask,
                    rotator_enabled_mask: ip.rotator_enabled_mask,
                    pdma_user_ch_mask: ip.pdma_user_owned_ch_mask,
                    sched_arc_enabled_mask: ip.sched_arc_enabled_mask,
                    nic_ports_mask: ip.nic_ports_mask,
                    nic_ports_external_mask: ip.nic_ports_external_mask,
                    first_user_interrupt: ip.first_available_interrupt_id,
                    num_user_interrupts: ip.number_of_user_interrupts,
                    tpc_interrupt_id: ip.tpc_interrupt_id,
                    num_of_events: ip.num_of_events,
                    engine_core_interrupt_reg_addr: ip.engine_core_interrupt_reg_addr,
                };

                snap.memory.dram_enabled = ip.dram_enabled != 0;
                snap.memory.dram_user_bytes = ip.dram_size;
                snap.memory.dram_reserved_bytes = ip.reserved_dram_size;
                snap.memory.dram_total_bytes = ip.dram_size.saturating_add(ip.reserved_dram_size);
                snap.memory.dram_page_size_bytes = ip.dram_page_size;
                snap.memory.dram_default_alloc_page_bytes = ip.device_mem_alloc_default_page_size;
                snap.memory.dram_base_addr = ip.dram_base_address;
                snap.memory.sram_size_bytes = ip.sram_size;
                snap.memory.sram_base_addr = ip.sram_base_address;
            }

            if let Ok(st) = ctrl.info_struct::<HlInfoDeviceStatus>(HL_INFO_DEVICE_STATUS, 0) {
                snap.status_code = Some(st.status);
                snap.soft_reset_stall = Some(st.soft_reset_stall);
            }

            if let Ok(du) = ctrl.info_struct::<HlInfoDramUsage>(HL_INFO_DRAM_USAGE, 0) {
                snap.memory.dram_free_bytes = Some(du.dram_free_mem);
                snap.memory.dram_ctx_used_bytes = Some(du.ctx_dram_mem);
            }

            if let Ok(idle) = ctrl.info_struct::<HlInfoHwIdle>(HL_INFO_HW_IDLE, 0) {
                snap.is_idle = Some(idle.is_idle != 0);
                snap.busy_engines = decode_busy_engines(&idle.busy_engines_mask_ext);
            }

            if let Ok(util) = ctrl.info_struct::<HlInfoDeviceUtilization>(HL_INFO_DEVICE_UTILIZATION, 100)
            {
                snap.utilization_pct = Some(util.utilization);
            }

            if let Ok(clk) = ctrl.info_struct::<HlInfoClkRate>(HL_INFO_CLK_RATE, 0) {
                snap.clk_cur_mhz = Some(clk.cur_clk_rate_mhz);
                snap.clk_max_mhz = Some(clk.max_clk_rate_mhz);
            }

            if let Ok(rc) = ctrl.info_struct::<HlInfoResetCount>(HL_INFO_RESET_COUNT, 0) {
                snap.hard_reset_cnt = Some(rc.hard_reset_cnt);
                snap.soft_reset_cnt = Some(rc.soft_reset_cnt);
            }

            if let Ok(ts) = ctrl.info_struct::<HlInfoTimeSync>(HL_INFO_TIME_SYNC, 0) {
                snap.time_sync = Some(TimeSync {
                    device_time: ts.device_time,
                    host_time_ns: ts.host_time,
                    tsc_time: ts.tsc_time,
                });
            }

            if let Ok(pc) = ctrl.info_struct::<HlInfoPciCounters>(HL_INFO_PCI_COUNTERS, 0) {
                snap.pcie.rx_throughput_kbps = Some(pc.rx_throughput);
                snap.pcie.tx_throughput_kbps = Some(pc.tx_throughput);
                snap.pcie.replay_cnt = Some(pc.replay_cnt);
            }

            if let Ok(ct) = ctrl.info_struct::<HlInfoClkThrottle>(HL_INFO_CLK_THROTTLE_REASON, 0) {
                snap.throttle = Some(ThrottleInfo {
                    reason_mask: ct.clk_throttling_reason,
                    power_active: (ct.clk_throttling_reason & 1) != 0,
                    thermal_active: (ct.clk_throttling_reason & 2) != 0,
                    power_timestamp_us: ct.clk_throttling_timestamp_us[0],
                    thermal_timestamp_us: ct.clk_throttling_timestamp_us[1],
                    power_duration_ns: ct.clk_throttling_duration_ns[0],
                    thermal_duration_ns: ct.clk_throttling_duration_ns[1],
                });
            }

            for dcore in 0..4u32 {
                if let Ok(sm) = ctrl.info_struct::<HlInfoSyncManager>(HL_INFO_SYNC_MANAGER, dcore) {
                    snap.sync_managers.push(SyncManagerDcore {
                        dcore,
                        first_available_sob: sm.first_available_sync_object,
                        first_available_mon: sm.first_available_monitor,
                        first_available_cq: sm.first_available_cq,
                    });
                }
            }

            if let Ok(en) = ctrl.info_struct::<HlInfoEnergy>(HL_INFO_TOTAL_ENERGY, 0) {
                snap.total_energy_mj = Some(en.total_energy_consumption);
            }

            if let Ok(pw) = ctrl.info_struct::<HlPowerInfo>(HL_INFO_POWER, 0) {
                snap.power_cur_mw = Some(pw.power);
            }

            for (idx, name) in GAUDI2_PLL_NAMES.iter().enumerate() {
                if let Ok(pll) = ctrl.info_struct::<HlPllFrequencyInfo>(HL_INFO_PLL_FREQUENCY, idx as u32)
                {
                    snap.plls.push(PllReading {
                        index: idx,
                        name: (*name).to_string(),
                        outputs_mhz: pll.output,
                    });
                }
            }

            if let Ok(os) = ctrl.info_struct::<HlOpenStatsInfo>(HL_INFO_OPEN_STATS, 0) {
                snap.open_stats = Some(OpenStats {
                    open_counter: os.open_counter,
                    last_open_period_ms: os.last_open_period_ms,
                    is_compute_ctx_active: os.is_compute_ctx_active != 0,
                    compute_ctx_in_release: os.compute_ctx_in_release != 0,
                    compute_ctx_has_mapped_resources: os.compute_ctx_has_mapped_resources != 0,
                });
            }

            if let Ok(mask) = ctrl.info_struct::<u64>(HL_INFO_DEV_MEM_ALLOC_PAGE_SIZES, 0) {
                snap.memory.alloc_page_order_mask = Some(mask);
            }

            if let Ok(rrows) =
                ctrl.info_struct::<CpucpHbmRowReplacedRowsInfo>(HL_INFO_DRAM_REPLACED_ROWS, 0)
            {
                let count = (rrows.num_replaced_rows as usize).min(CPUCP_HBM_ROW_REPLACE_MAX);
                for row in &rrows.replaced_rows[..count] {
                    snap.memory.hbm_replaced_rows.push(HbmReplacedRow {
                        hbm_idx: row.hbm_idx,
                        pc: row.pc,
                        sid: row.sid,
                        bank_idx: row.bank_idx,
                        row_addr: row.row_addr,
                        cause: row_replace_cause_name(row.replaced_row_cause).into(),
                    });
                }
            }

            if let Ok(pending) = ctrl.info_struct::<u32>(HL_INFO_DRAM_PENDING_ROWS, 0) {
                snap.memory.hbm_pending_rows = Some(pending);
            }

            if let Ok(cs) = ctrl.info_struct::<HlInfoCsCounters>(HL_INFO_CS_COUNTERS, 0) {
                snap.health.cs_drops = Some(CsDropCounters {
                    out_of_mem_total: cs.total_out_of_mem_drop_cnt,
                    parsing_total: cs.total_parsing_drop_cnt,
                    queue_full_total: cs.total_queue_full_drop_cnt,
                    dev_in_reset_total: cs.total_device_in_reset_drop_cnt,
                    max_in_flight_total: cs.total_max_cs_in_flight_drop_cnt,
                    validation_total: cs.total_validation_drop_cnt,
                });
            }

            if let Ok(t) = ctrl.info_struct::<i64>(HL_INFO_LAST_ERR_OPEN_DEV_TIME, 0)
                && t != 0
            {
                snap.health.last_err_open_dev_time = Some(t);
            }

            if let Ok(ev) = ctrl.info_struct::<HlInfoCsTimeoutEvent>(HL_INFO_CS_TIMEOUT_EVENT, 0)
                && ev.timestamp != 0
            {
                snap.health.last_cs_timeout = Some((ev.timestamp, ev.seq));
            }

            if let Ok(ev) = ctrl.info_boxed::<HlInfoRazwiEvent>(HL_INFO_RAZWI_EVENT, 0)
                && ev.timestamp != 0
            {
                let n = (ev.num_of_possible_engines as usize).min(128);
                let engs: Vec<String> = ev.engine_id[..n]
                    .iter()
                    .map(|&id| gaudi2_engine_name(id))
                    .collect();
                snap.health.last_razwi = Some(format!(
                    "ts={} addr=0x{:x} flags=0x{:02x} engines=[{}]",
                    ev.timestamp,
                    ev.addr,
                    ev.flags,
                    engs.join(", ")
                ));
            }

            if let Ok(ev) = ctrl.info_struct::<HlPageFaultInfo>(HL_INFO_PAGE_FAULT_EVENT, 0)
                && ev.timestamp != 0
            {
                snap.health.last_page_fault = Some(format!(
                    "ts={} addr=0x{:x} engine={}",
                    ev.timestamp,
                    ev.addr,
                    gaudi2_engine_name(ev.engine_id)
                ));
            }

            if let Ok(ev) =
                ctrl.info_boxed::<HlInfoUndefinedOpcodeEvent>(HL_INFO_UNDEFINED_OPCODE_EVENT, 0)
                && ev.timestamp != 0
            {
                snap.health.last_undef_opcode = Some(format!(
                    "ts={} engine={} stream={} cq=0x{:x} ({}B)",
                    ev.timestamp,
                    gaudi2_engine_name(ev.engine_id as u16),
                    ev.stream_id,
                    ev.cq_addr,
                    ev.cq_size
                ));
            }

            if let Ok(ev) = ctrl.info_struct::<HlInfoHwErrEvent>(HL_INFO_HW_ERR_EVENT, 0)
                && ev.timestamp != 0
            {
                snap.health.last_hw_err = Some((ev.timestamp, ev.event_id));
            }

            if let Ok(ev) = ctrl.info_struct::<HlInfoFwErrEvent>(HL_INFO_FW_ERR_EVENT, 0)
                && ev.timestamp != 0
            {
                snap.health.last_fw_err = Some((ev.timestamp, ev.err_type, ev.event_id));
            }

            if let Ok(ev) =
                ctrl.info_struct::<HlInfoEngineErrEvent>(HL_INFO_USER_ENGINE_ERR_EVENT, 0)
                && ev.timestamp != 0
            {
                snap.health.last_engine_err = Some((
                    ev.timestamp,
                    gaudi2_engine_name(ev.engine_id),
                    ev.error_count,
                ));
            }

            // Aggregate HW events since driver load
            let num_events = snap.cores.num_of_events as usize;
            if num_events > 0 && num_events <= 4096 {
                let mut raw_ev = vec![0u8; num_events * 4];
                if ctrl
                    .info_raw(HL_INFO_HW_EVENTS_AGGREGATE, &mut raw_ev, 0)
                    .is_ok()
                    || ctrl.info_raw(HL_INFO_HW_EVENTS, &mut raw_ev, 0).is_ok()
                {
                    for (i, chunk) in raw_ev.chunks_exact(4).enumerate() {
                        let cnt = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                        if cnt > 0 {
                            snap.health.nonzero_hw_events.push((i, cnt));
                        }
                    }
                }
            }

            // Module params + DRM accel flag
            if let Ok(mp) = ctrl.info_struct::<HlInfoModuleParams>(HL_INFO_MODULE_PARAMS, 0) {
                snap.module_params = Some(DriverModuleParams {
                    tpc_mask: mp.tpc_mask,
                    mme_enable: mp.mme_enable != 0,
                    decoder_mask: mp.decoder_mask,
                    rotator_mask: mp.rotator_mask,
                    nic_ports_mask: mp.nic_ports_mask,
                    nic_lanes_per_port: mp.nic_lanes_per_port,
                    dram_enable: mp.dram_enable != 0,
                    cpu_enable: mp.cpu_enable != 0,
                    cpu_queues_enable: mp.cpu_queues_enable != 0,
                    mmu_enable: mp.mmu_enable != 0,
                    huge_page_opt: mp.gaudi_huge_page_optimization != 0,
                    clock_gating: mp.clock_gating != 0 || mp.clock_gating_ext != 0,
                    security_enable: mp.security_enable != 0,
                    sram_scrambler: mp.sram_scrambler_enable != 0,
                    dram_scrambler: mp.dram_scrambler_enable != 0,
                    hbm_ecc: mp.hbm_ecc_enable != 0,
                    dram_page_scrub: mp.dram_page_scrub != 0,
                    heartbeat: mp.heartbeat != 0,
                    reset_on_lockup: mp.reset_on_lockup != 0,
                    hard_reset_on_fw_events: mp.hard_reset_on_fw_events != 0,
                    timeout_locked_sec: mp.timeout_locked,
                    cache_enabled: mp.cache_enabled != 0,
                    axi_drain: mp.axi_drain,
                    fw_loading: ((mp.fw_loading_ext as u64) << 32) | (mp.fw_loading as u64),
                });
            }

            if let Ok(v) = ctrl.info_struct::<u64>(HL_INFO_CONFIG_DRM_ACCEL_ENABLED, 0) {
                snap.drm_accel_enabled = Some(v != 0);
            }

            // Live signed struct cpucp_info (raw eFuse binning masks + firmware metadata!)
            let dev_signed_data: Option<CachedDevSigned> = if let Some(ref cb) = cached_boot {
                cb.dev_signed.clone()
            } else {
                let nonce = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() ^ (d.as_secs() as u32))
                    .unwrap_or(0x62_63_7a_01);
                ctrl.info_boxed::<HlInfoSigned>(HL_INFO_DEV_SIGNED, nonce)
                    .ok()
                    .map(|si| {
                        let mut cds = CachedDevSigned {
                            pub_len: si.pub_data_len,
                            cert_len: si.certificate_len,
                            sig_len: si.info_sig_len,
                            ..Default::default()
                        };
                        let len = (si.dev_info_len as usize).min(SEC_DEV_INFO_BUF_SZ);
                        if let Some(ci) = decode_cpucp_info(&si.dev_info[..len]) {
                            cds.card_name = cstr_from_bytes(&ci.card_name);
                            cds.fuse_version = cstr_from_bytes(&ci.fuse_version);
                            cds.card_type = Some(ci.card_type);
                            cds.card_location = Some(ci.card_location);
                            cds.interposer_version = Some(ci.interposer_version);
                            cds.substrate_version = Some(ci.substrate_version);
                            cds.eq_health_check_supported = Some(ci.eq_health_check_supported != 0);
                            cds.cpld_version_u32 = Some(ci.cpld_version);
                            cds.cpld_timestamp = Some(ci.cpld_timestamp);
                            cds.infineon_ver = Some(ci.infineon_version);
                            cds.infineon_2nd_ver = Some(ci.infineon_second_stage_version);
                            cds.fw_os_ver = cstr_from_bytes(&ci.fw_os_version);
                            cds.armcp_kernel_ver = cstr_from_bytes(&ci.kernel_version);
                            cds.cpucp_sec_cfg = Some(ci.sec_info.config);
                            cds.cpucp_keys_num = Some(ci.sec_info.keys_num);
                            cds.cpucp_revoked_keys = Some(ci.sec_info.revoked_keys);
                            cds.cpucp_min_svn = Some(ci.sec_info.min_svn);

                            let mut pll_hex = String::with_capacity(PLL_MAP_LEN * 2);
                            for b in ci.pll_map {
                                pll_hex.push_str(&format!("{b:02x}"));
                            }
                            cds.pll_map_hex = Some(pll_hex);
                            cds.cpucp_active_sensor_count = Some(
                                ci.sensors
                                    .iter()
                                    .filter(|s| s.sensor_type != 0 || s.flags != 0)
                                    .count(),
                            );
                            cds.cpucp_dram_size = ci.dram_size;
                            cds.tpc_bin = Some(ci.tpc_binning_mask);
                            cds.dec_bin = Some(ci.decoder_binning_mask);
                            cds.mme_bin = Some(ci.mme_binning_mask);
                            cds.rot_bin = Some(ci.rot_binning_mask);
                            cds.edma_bin = Some(ci.edma_binning_mask);
                            cds.dram_bin = Some(ci.dram_binning_mask);
                            cds.xbar_bin = Some(ci.xbar_binning_mask);
                            cds.sram_bin = Some(ci.sram_binning);
                            cds.mem_repair = Some(ci.memory_repair_flag);
                        }
                        cds
                    })
            };

            if let Some(ref cds) = dev_signed_data {
                snap.security.dev_signed_ok = true;
                snap.security.dev_signed_pub_len = cds.pub_len;
                snap.security.dev_signed_cert_len = cds.cert_len;
                snap.security.dev_signed_sig_len = cds.sig_len;
                if !cds.card_name.is_empty() {
                    snap.card_name = cds.card_name.clone();
                }
                if !cds.fuse_version.is_empty() {
                    snap.fuse_version = cds.fuse_version.clone();
                }
                if cds.card_type.is_some() {
                    snap.card_type = cds.card_type;
                    snap.card_location = cds.card_location;
                    snap.interposer_version = cds.interposer_version;
                    snap.substrate_version = cds.substrate_version;
                    snap.eq_health_check_supported = cds.eq_health_check_supported;
                    snap.firmware.cpld_version_u32 = cds.cpld_version_u32;
                    snap.firmware.cpld_timestamp = cds.cpld_timestamp;
                    snap.firmware.infineon_ver = cds.infineon_ver;
                    snap.firmware.infineon_2nd_ver = cds.infineon_2nd_ver;
                    if snap.firmware.fw_os_ver.is_empty() {
                        snap.firmware.fw_os_ver = cds.fw_os_ver.clone();
                    }
                    if snap.firmware.armcp_kernel_ver.is_empty() {
                        snap.firmware.armcp_kernel_ver = cds.armcp_kernel_ver.clone();
                    }
                    snap.security.cpucp_sec_cfg = cds.cpucp_sec_cfg;
                    snap.security.cpucp_keys_num = cds.cpucp_keys_num;
                    snap.security.cpucp_revoked_keys = cds.cpucp_revoked_keys;
                    snap.security.cpucp_min_svn = cds.cpucp_min_svn;
                    snap.pll_map_hex = cds.pll_map_hex.clone();
                    snap.cpucp_active_sensor_count = cds.cpucp_active_sensor_count;
                    cpucp_dram_size = cds.cpucp_dram_size;
                    if cpucp_dram_size > 0 {
                        snap.memory.dram_total_bytes = cpucp_dram_size;
                    }
                    tpc_bin = cds.tpc_bin;
                    dec_bin = cds.dec_bin;
                    mme_bin = cds.mme_bin;
                    rot_bin = cds.rot_bin;
                    edma_bin = cds.edma_bin;
                    dram_bin = cds.dram_bin;
                    xbar_bin = cds.xbar_bin;
                    sram_bin = cds.sram_bin;
                    mem_repair = cds.mem_repair;
                }
            }

            // TPM 2.0 Attestation (PCR digests)
            let attest_data: Option<CachedAttest> = if let Some(ref cb) = cached_boot {
                cb.attest.clone()
            } else {
                let nonce = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() ^ (d.as_secs() as u32) ^ 0x55aa)
                    .unwrap_or(0x62_63_7a_02);
                ctrl.info_boxed::<HlInfoSecAttest>(HL_INFO_SECURED_ATTESTATION, nonce)
                    .ok()
                    .map(|sa| {
                        let mut pcrs_hex = Vec::new();
                        let plen = sa.pcr_reg_len as usize;
                        let pcnt = sa.pcr_num_reg as usize;
                        if plen > 0 && pcnt * plen <= SEC_PCR_DATA_BUF_SZ {
                            for i in 0..pcnt {
                                let slice = &sa.pcr_data[i * plen..(i + 1) * plen];
                                let mut hex = String::with_capacity(plen * 2);
                                for b in slice {
                                    hex.push_str(&format!("{b:02x}"));
                                }
                                pcrs_hex.push(hex);
                            }
                        }
                        CachedAttest {
                            pcr_count: sa.pcr_num_reg,
                            pcr_len: sa.pcr_reg_len,
                            quote_len: sa.pcr_quote_len,
                            pub_len: sa.pub_data_len,
                            cert_len: sa.certificate_len,
                            sig_len: sa.quote_sig_len,
                            pcrs_hex,
                        }
                    })
            };

            if let Some(ref at) = attest_data {
                snap.security.attest_ok = true;
                snap.security.attest_pcr_count = at.pcr_count;
                snap.security.attest_pcr_len = at.pcr_len;
                snap.security.attest_quote_len = at.quote_len;
                snap.security.attest_pub_len = at.pub_len;
                snap.security.attest_cert_len = at.cert_len;
                snap.security.attest_sig_len = at.sig_len;
                snap.security.pcrs_hex = at.pcrs_hex.clone();
            }

            // Firmware Generic Requests: FDT versions (boot-immutable), P-states, Power limits
            if let Some(ref cb) = cached_boot {
                snap.firmware.fdt_versions = cb.fdt_versions.clone();
            } else {
                let mut fdt_buf = vec![0u8; 8192];
                if ctrl
                    .info_raw(HL_INFO_FW_GENERIC_REQ, &mut fdt_buf, HL_PASSTHROUGH_VERSIONS)
                    .is_ok()
                {
                    snap.firmware.fdt_versions = parse_fdt_properties(&fdt_buf);
                }
            }

            // Populate boot-immutable cache if enabled and this was a fresh read.
            if cached_boot.is_none()
                && let Some(c) = cache
            {
                c.put(
                    cand.pci_bdf.clone(),
                    CachedBootData {
                        hard_reset_cnt: snap.hard_reset_cnt,
                        eeprom: snap.eeprom.clone(),
                        dev_signed: dev_signed_data,
                        attest: attest_data,
                        fdt_versions: snap.firmware.fdt_versions.clone(),
                    },
                );
            }

            if let Ok(ps) = ctrl.info_struct::<u32>(HL_INFO_FW_GENERIC_REQ, HL_GET_P_STATE) {
                snap.current_p_state = Some(ps);
            }

            let mut pstates_buf = [0u8; 64];
            if ctrl
                .info_raw(
                    HL_INFO_FW_GENERIC_REQ,
                    &mut pstates_buf,
                    HL_GET_SUPPORTED_P_STATES,
                )
                .is_ok()
            {
                let count = u16::from_le_bytes([pstates_buf[0], pstates_buf[1]]) as usize;
                let capped = count.min(31);
                for i in 0..capped {
                    let off = 2 + i * 2;
                    let val = u16::from_le_bytes([pstates_buf[off], pstates_buf[off + 1]]);
                    snap.supported_p_states.push(val);
                }
            }

            if let Ok(lim) = ctrl.info_struct::<CpucpPowerLimitConstraints>(
                HL_INFO_FW_GENERIC_REQ,
                HL_GET_POWER_LIMIT_CONSTRAINTS,
            ) && lim.max_limit > 0
            {
                snap.power_limit_min_mw = Some(lim.min_limit);
                snap.power_limit_max_mw = Some(lim.max_limit);
            }

            // Per-port Habana RoCE / NIC link states (0..23)
            let mut ports_up = 0usize;
            for p in 0..24u32 {
                let enabled = (snap.cores.nic_ports_mask & (1u64 << p)) != 0;
                let external = (snap.cores.nic_ports_external_mask & (1u64 << p)) != 0;
                let (link_up, port_open, link_qual) = match ctrl
                    .info_struct::<HlInfoHabanaLinkState>(HL_INFO_HABANA_LINK_STATE, p)
                {
                    Ok(st) => {
                        let up = st.up != 0;
                        if up {
                            ports_up += 1;
                        }
                        (
                            Some(up),
                            Some(st.port_open != 0),
                            Some(link_qual_name(st.link_qual).to_string()),
                        )
                    }
                    Err(_) => (None, None, None),
                };
                snap.network.ports.push(NicPortStatus {
                    port: p,
                    enabled,
                    external,
                    link_up,
                    port_open,
                    link_qual,
                    ..Default::default()
                });
            }
            snap.network.ports_up = ports_up;
            snap.network.ports_total = 24;
        }
        Err(e) => {
            snap.control_access_error = Some(format!(
                "Could not open {}: {e} (showing sysfs/hwmon/EEPROM data only)",
                cand.control_dev_path.display()
            ));
            for p in 0..24u32 {
                snap.network.ports.push(NicPortStatus {
                    port: p,
                    ..Default::default()
                });
            }
            snap.network.ports_total = 24;
        }
    }

    if snap.card_name.is_empty() {
        snap.card_name = snap
            .hwmon
            .as_ref()
            .map(|h| h.hwmon_name.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| snap.device_type_sysfs.clone());
    }

    // InfiniBand / RoCE sysfs (populates node_guid, fw_ver, per-port state/rate)
    collect_infiniband(dev_dir, &mut snap.network);

    // Binning analysis
    let total_dram = if cpucp_dram_size > 0 {
        cpucp_dram_size
    } else {
        snap.memory.dram_total_bytes
    };
    snap.binning = analyze_binning(
        &snap.cores,
        total_dram,
        tpc_bin,
        dec_bin,
        mme_bin,
        rot_bin,
        edma_bin,
        dram_bin,
        xbar_bin,
        sram_bin,
        mem_repair,
    );

    snap
}

pub fn collect_host_snapshot_with_cache(
    filter: Option<&str>,
    cache: Option<&BootCache>,
) -> HostSnapshot {
    let hostname = read_trim(Path::new("/proc/sys/kernel/hostname"));
    let kernel_release = read_trim(Path::new("/proc/sys/kernel/osrelease"));
    let timestamp_utc = format_utc_now();

    let candidates: Vec<DiscoveredCandidate> = discover_candidates()
        .into_iter()
        .filter(|c| match filter {
            None | Some("all") => true,
            Some(sel) => {
                if let Ok(idx) = sel.parse::<u32>() {
                    c.index == idx
                } else {
                    c.accel_name.eq_ignore_ascii_case(sel)
                        || c.pci_bdf.eq_ignore_ascii_case(sel)
                        || c.pci_bdf.ends_with(sel)
                }
            }
        })
        .collect();

    // Probe all discovered Gaudi units in parallel so multi-unit OAM systems
    // (e.g. 4x/8x HLS2 boards) finish in ~1-card latency rather than N x latency.
    let devices: Vec<DeviceSnapshot> = if candidates.len() <= 1 {
        candidates
            .iter()
            .map(|c| collect_device(c, cache))
            .collect()
    } else {
        std::thread::scope(|scope| {
            let handles: Vec<_> = candidates
                .iter()
                .map(|c| scope.spawn(move || collect_device(c, cache)))
                .collect();
            handles
                .into_iter()
                .filter_map(|h| h.join().ok())
                .collect()
        })
    };

    HostSnapshot {
        hostname,
        kernel_release,
        timestamp_utc,
        devices,
    }
}
