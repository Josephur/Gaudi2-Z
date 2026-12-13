//! High-level data model and decoders for Gaudi 2 hardware, binning, telemetry, and firmware.

use crate::eeprom::EepromInfo;
use crate::fdt::FdtProperty;
use crate::sensors::HwmonSnapshot;

#[derive(Debug, Clone, Default)]
pub struct HostSnapshot {
    pub hostname: String,
    pub kernel_release: String,
    pub timestamp_utc: String,
    pub devices: Vec<DeviceSnapshot>,
}

#[derive(Debug, Clone, Default)]
pub struct DeviceSnapshot {
    pub index: u32,
    pub accel_name: String,
    pub control_dev_path: String,
    pub sysfs_path: String,
    pub control_access_error: Option<String>,

    // Identity & Topology
    pub pci_bdf: String,
    pub vendor_id: u16,
    pub device_id: u16,
    pub subsys_vendor_id: u16,
    pub subsys_device_id: u16,
    pub revision_id: u8,
    pub device_type_sysfs: String,
    pub card_name: String,
    pub card_type: Option<u32>,
    pub card_location: Option<u32>,
    pub module_id: Option<u32>,
    pub server_type: Option<u16>,
    pub fuse_version: String,
    pub interposer_version: Option<u8>,
    pub substrate_version: Option<u8>,
    pub mme_master_slave_mode: Option<bool>,
    pub odp_supported: Option<bool>,
    pub drm_accel_enabled: Option<bool>,
    pub eq_health_check_supported: Option<bool>,

    // Live Status & Activity
    pub status_sysfs: String,
    pub status_code: Option<u32>,
    pub soft_reset_stall: Option<u32>,
    pub is_idle: Option<bool>,
    pub busy_engines: Vec<String>,
    pub utilization_pct: Option<u32>,
    pub hard_reset_cnt: Option<u32>,
    pub soft_reset_cnt: Option<u32>,
    pub open_stats: Option<OpenStats>,
    pub time_sync: Option<TimeSync>,

    // Clocks, PLLs, Power, P-States
    pub clk_cur_mhz: Option<u32>,
    pub clk_max_mhz: Option<u32>,
    pub plls: Vec<PllReading>,
    pub pll_map_hex: Option<String>,
    pub psoc_pci_pll: Option<PciPllParams>,
    pub throttle: Option<ThrottleInfo>,
    pub power_cur_mw: Option<u64>,
    pub power_max_cap_mw: Option<u64>,
    pub power_limit_min_mw: Option<u32>,
    pub power_limit_max_mw: Option<u32>,
    pub total_energy_mj: Option<u64>,
    pub current_p_state: Option<u32>,
    pub supported_p_states: Vec<u16>,

    // Cores, Enabled Masks & Raw eFuse Binning
    pub cores: CoreSummary,
    pub binning: BinningReport,

    // Memory (HBM & SRAM) + Sync Managers
    pub memory: MemoryInfo,
    pub sync_managers: Vec<SyncManagerDcore>,

    // Sensors (hwmon)
    pub hwmon: Option<HwmonSnapshot>,
    pub cpucp_active_sensor_count: Option<usize>,

    // EEPROM FRU
    pub eeprom: Option<EepromInfo>,

    // Firmware & Security / TPM Attestation
    pub firmware: FirmwareInfo,
    pub security: SecurityInfo,

    // PCIe & RoCE/NIC Network
    pub pcie: PcieInfo,
    pub network: NetworkInfo,

    // Health, Errors, Events & Driver Module Params
    pub health: HealthInfo,
    pub module_params: Option<DriverModuleParams>,
}

#[derive(Debug, Clone, Default)]
pub struct OpenStats {
    pub open_counter: u64,
    pub last_open_period_ms: u64,
    pub is_compute_ctx_active: bool,
    pub compute_ctx_in_release: bool,
    pub compute_ctx_has_mapped_resources: bool,
}

#[derive(Debug, Clone, Default)]
pub struct TimeSync {
    pub device_time: u64,
    pub host_time_ns: u64,
    pub tsc_time: u64,
}

#[derive(Debug, Clone)]
pub struct PllReading {
    pub index: usize,
    pub name: String,
    pub outputs_mhz: [u16; 4],
}

#[derive(Debug, Clone, Default)]
pub struct PciPllParams {
    pub nr: u32,
    pub nf: u32,
    pub od: u32,
    pub div_factor: u32,
}

#[derive(Debug, Clone, Default)]
pub struct ThrottleInfo {
    pub reason_mask: u32,
    pub power_active: bool,
    pub thermal_active: bool,
    pub power_timestamp_us: u64,
    pub thermal_timestamp_us: u64,
    pub power_duration_ns: u64,
    pub thermal_duration_ns: u64,
}

#[derive(Debug, Clone, Default)]
pub struct CoreSummary {
    pub tpc_enabled_mask: u64,
    pub mme_enabled_mask: u32,
    pub edma_enabled_mask: u32,
    pub decoder_enabled_mask: u32,
    pub rotator_enabled_mask: u32,
    pub pdma_user_ch_mask: u64,
    pub sched_arc_enabled_mask: u32,
    pub nic_ports_mask: u64,
    pub nic_ports_external_mask: u64,
    pub first_user_interrupt: u16,
    pub num_user_interrupts: u16,
    pub tpc_interrupt_id: u16,
    pub num_of_events: u32,
    pub engine_core_interrupt_reg_addr: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitBinState {
    Active,
    SpareParked,
    SpareSubstituting,
    BinnedRemapped,
    Disabled,
}

impl UnitBinState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::SpareParked => "SPARE PARKED",
            Self::SpareSubstituting => "SPARE ACTIVE",
            Self::BinnedRemapped => "BINNED",
            Self::Disabled => "DISABLED",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PhysicalUnitStatus {
    pub bit: u32,
    pub name: String,
    pub dcore: String,
    pub is_spare: bool,
    pub state: UnitBinState,
}

#[derive(Debug, Clone, Default)]
pub struct BinningReport {
    pub raw_from_cpucp: bool,
    pub tpc_binning_mask: Option<u64>,
    pub decoder_binning_mask: Option<u64>,
    pub mme_binning_mask: Option<u64>,
    pub rot_binning_mask: Option<u32>,
    pub edma_binning_mask: Option<u8>,
    pub dram_binning_mask: Option<u8>,
    pub xbar_binning_mask: Option<u8>,
    pub sram_binning: Option<u8>,
    pub memory_repair_flag: Option<u8>,

    pub any_primary_core_binned: bool,
    pub verdict: String,
    pub tpc_summary: String,
    pub vdec_summary: String,
    pub hbm_summary: String,
    pub edma_summary: String,
    pub mme_summary: String,
    pub sram_summary: String,
    pub xbar_summary: String,
    pub rot_summary: String,

    pub tpcs: Vec<PhysicalUnitStatus>,
    pub vdecs: Vec<PhysicalUnitStatus>,
    pub mmes: Vec<PhysicalUnitStatus>,
    pub edmas: Vec<PhysicalUnitStatus>,
    pub hbms: Vec<PhysicalUnitStatus>,
    pub xbars: Vec<PhysicalUnitStatus>,
    pub rotators: Vec<PhysicalUnitStatus>,
}

#[derive(Debug, Clone, Default)]
pub struct HbmReplacedRow {
    pub hbm_idx: u8,
    pub pc: u8,
    pub sid: u8,
    pub bank_idx: u8,
    pub row_addr: u16,
    pub cause: String,
}

#[derive(Debug, Clone, Default)]
pub struct MemoryInfo {
    pub dram_enabled: bool,
    pub dram_total_bytes: u64,
    pub dram_user_bytes: u64,
    pub dram_reserved_bytes: u64,
    pub dram_free_bytes: Option<u64>,
    pub dram_ctx_used_bytes: Option<u64>,
    pub dram_page_size_bytes: u64,
    pub dram_default_alloc_page_bytes: u64,
    pub dram_base_addr: u64,
    pub alloc_page_order_mask: Option<u64>,
    pub sram_size_bytes: u32,
    pub sram_base_addr: u64,
    pub hbm_replaced_rows: Vec<HbmReplacedRow>,
    pub hbm_pending_rows: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct SyncManagerDcore {
    pub dcore: u32,
    pub first_available_sob: u32,
    pub first_available_mon: u32,
    pub first_available_cq: u32,
}

#[derive(Debug, Clone, Default)]
pub struct FirmwareInfo {
    pub driver_ver: String,
    pub preboot_btl_ver: String,
    pub uboot_ver: String,
    pub armcp_ver: String,
    pub armcp_kernel_ver: String,
    pub fw_os_ver: String,
    pub cpld_ver_sysfs: String,
    pub cpld_version_u32: Option<u32>,
    pub cpld_timestamp: Option<u32>,
    pub vrm_ver_sysfs: String,
    pub infineon_ver: Option<u32>,
    pub infineon_2nd_ver: Option<u32>,
    pub thermal_ver: String,
    pub fdt_versions: Vec<FdtProperty>,
}

#[derive(Debug, Clone, Default)]
pub struct SecurityInfo {
    pub security_enabled: bool,
    pub cpucp_sec_cfg: Option<u8>,
    pub cpucp_keys_num: Option<u8>,
    pub cpucp_revoked_keys: Option<u8>,
    pub cpucp_min_svn: Option<u8>,
    pub dev_signed_ok: bool,
    pub dev_signed_pub_len: u16,
    pub dev_signed_cert_len: u16,
    pub dev_signed_sig_len: u8,
    pub attest_ok: bool,
    pub attest_pcr_count: u8,
    pub attest_pcr_len: u8,
    pub attest_quote_len: u16,
    pub attest_pub_len: u16,
    pub attest_cert_len: u16,
    pub attest_sig_len: u8,
    pub pcrs_hex: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PciBar {
    pub index: usize,
    pub start: u64,
    pub end: u64,
    pub size: u64,
    pub flags: u64,
    pub label: String,
}

#[derive(Debug, Clone, Default)]
pub struct PcieInfo {
    pub current_link_speed: String,
    pub current_link_width: String,
    pub max_link_speed: String,
    pub max_link_width: String,
    pub power_state: String,
    pub numa_node: String,
    pub local_cpulist: String,
    pub irq: String,
    pub msi_irq_count: usize,
    pub dma_mask_bits: String,
    pub ari_enabled: String,
    pub bars: Vec<PciBar>,
    pub rx_throughput_kbps: Option<u64>,
    pub tx_throughput_kbps: Option<u64>,
    pub replay_cnt: Option<u64>,
    pub aer_correctable: Vec<(String, u64)>,
    pub aer_nonfatal: Vec<(String, u64)>,
    pub aer_fatal: Vec<(String, u64)>,
}

#[derive(Debug, Clone, Default)]
pub struct NicPortStatus {
    pub port: u32,
    pub enabled: bool,
    pub external: bool,
    pub link_up: Option<bool>,
    pub port_open: Option<bool>,
    pub link_qual: Option<String>,
    pub ib_state: String,
    pub ib_phys_state: String,
    pub ib_rate: String,
    pub ib_link_layer: String,
}

#[derive(Debug, Clone, Default)]
pub struct NetworkInfo {
    pub ib_device_name: String,
    pub node_guid: String,
    pub sys_image_guid: String,
    pub ib_fw_ver: String,
    pub ports_mask_hex: String,
    pub ext_ports_mask_hex: String,
    pub ports_up: usize,
    pub ports_total: usize,
    pub ports: Vec<NicPortStatus>,
}

#[derive(Debug, Clone, Default)]
pub struct CsDropCounters {
    pub out_of_mem_total: u64,
    pub parsing_total: u64,
    pub queue_full_total: u64,
    pub dev_in_reset_total: u64,
    pub max_in_flight_total: u64,
    pub validation_total: u64,
}

#[derive(Debug, Clone, Default)]
pub struct HealthInfo {
    pub cs_drops: Option<CsDropCounters>,
    pub last_err_open_dev_time: Option<i64>,
    pub last_cs_timeout: Option<(i64, u64)>,
    pub last_razwi: Option<String>,
    pub last_page_fault: Option<String>,
    pub last_undef_opcode: Option<String>,
    pub last_hw_err: Option<(i64, u16)>,
    pub last_fw_err: Option<(i64, u16, u16)>,
    pub last_engine_err: Option<(i64, String, u16)>,
    pub nonzero_hw_events: Vec<(usize, u32)>,
}

#[derive(Debug, Clone, Default)]
pub struct DriverModuleParams {
    pub tpc_mask: u64,
    pub mme_enable: bool,
    pub decoder_mask: u32,
    pub rotator_mask: u32,
    pub nic_ports_mask: u32,
    pub nic_lanes_per_port: u32,
    pub dram_enable: bool,
    pub cpu_enable: bool,
    pub cpu_queues_enable: bool,
    pub mmu_enable: bool,
    pub huge_page_opt: bool,
    pub clock_gating: bool,
    pub security_enable: bool,
    pub sram_scrambler: bool,
    pub dram_scrambler: bool,
    pub hbm_ecc: bool,
    pub dram_page_scrub: bool,
    pub heartbeat: bool,
    pub reset_on_lockup: bool,
    pub hard_reset_on_fw_events: bool,
    pub timeout_locked_sec: u32,
    pub cache_enabled: bool,
    pub axi_drain: u32,
    pub fw_loading: u64,
}

pub fn pci_device_display_name(device_id: u16) -> &'static str {
    match device_id {
        0x1020 => "Intel Gaudi 2 (HL-2080 / HL-225)",
        0x1021 => "Intel Gaudi 2B",
        0x1022 => "Intel Gaudi 2C",
        0x1023 => "Intel Gaudi 2D",
        0x1024 => "Intel Gaudi 2E",
        0x1025 => "Intel Gaudi 2 (HL-288)",
        0x1000 => "Habana Gaudi 1 (HL-2000)",
        0x1060..=0x106f => "Intel Gaudi 3",
        _ => "Intel / Habana Accelerator",
    }
}

pub fn server_type_name(st: u16) -> &'static str {
    match st {
        0 => "Unknown / Standalone",
        1 => "HLS1 (8x Gaudi1 OAM)",
        2 => "HLS1H (4x Gaudi1 OAM)",
        3 => "Gaudi Type 1",
        4 => "Gaudi Type 2",
        5 => "HLS2 (8x Gaudi2 OAM, 21 int + 3 ext NIC)",
        6 => "HLS3 (deprecated)",
        7 => "Gaudi2 Type 1 (8x OAM, 21 int NIC)",
        8 => "HLS3 Full Scale-In",
        9 => "HLS3 Full Scale-Out",
        10 => "HLS3 Full OAM 3-Port Scale-Out",
        11 => "HLS3 Full OAM 6-Port Scale-Out",
        12 => "HLS3 Single-Port OAM",
        13 => "HL338 (4x Gaudi3 OAM)",
        14 => "HL288 (4x Gaudi2 OAM, 18 int + 4 ext NIC)",
        15 => "Gaudi3 Rack",
        16 => "Gaudi3 Rack Whitebox",
        _ => "Custom / Unrecognized",
    }
}

pub fn card_type_name(ct: u32) -> &'static str {
    match ct {
        0 => "PCIe Add-in Card",
        1 => "OAM / Mezzanine (PMC)",
        _ => "Unknown",
    }
}

pub fn device_status_name(code: u32) -> &'static str {
    match code {
        0 => "Operational",
        1 => "In Reset",
        2 => "Malfunction",
        3 => "Needs Reset",
        4 => "In Device Creation",
        5 => "In Reset (Post-Release)",
        _ => "Unknown",
    }
}

pub fn link_qual_name(q: u8) -> &'static str {
    match q {
        0 => "Poor",
        1 => "Good",
        2 => "Excellent",
        _ => "Unknown",
    }
}

pub fn row_replace_cause_name(c: u8) -> &'static str {
    match c {
        0 => "Double-Bit Error (DBE)",
        1 => "Single-Bit Error (SBE)",
        _ => "Unknown",
    }
}

pub fn gaudi2_engine_name(id: u16) -> String {
    match id {
        0 => "DCORE0_EDMA_0".into(),
        1 => "DCORE0_EDMA_1".into(),
        2 => "DCORE0_MME".into(),
        3..=8 => format!("DCORE0_TPC_{}", id - 3),
        9 => "DCORE0_DEC_0".into(),
        10 => "DCORE0_DEC_1".into(),
        11 => "DCORE1_EDMA_0".into(),
        12 => "DCORE1_EDMA_1".into(),
        13 => "DCORE1_MME".into(),
        14..=19 => format!("DCORE1_TPC_{}", id - 14),
        20 => "DCORE1_DEC_0".into(),
        21 => "DCORE1_DEC_1".into(),
        22 => "DCORE2_EDMA_0".into(),
        23 => "DCORE2_EDMA_1".into(),
        24 => "DCORE2_MME".into(),
        25..=30 => format!("DCORE2_TPC_{}", id - 25),
        31 => "DCORE2_DEC_0".into(),
        32 => "DCORE2_DEC_1".into(),
        33 => "DCORE3_EDMA_0".into(),
        34 => "DCORE3_EDMA_1".into(),
        35 => "DCORE3_MME".into(),
        36..=41 => format!("DCORE3_TPC_{}", id - 36),
        42 => "DCORE3_DEC_0".into(),
        43 => "DCORE3_DEC_1".into(),
        44 => "DCORE0_TPC_6 (Spare)".into(),
        45 => "PDMA_0".into(),
        46 => "PDMA_1".into(),
        47 => "ROT_0".into(),
        48 => "ROT_1".into(),
        49 => "PCIE_DEC_0".into(),
        50 => "PCIE_DEC_1".into(),
        51..=74 => {
            let n = id - 51;
            format!("NIC{}_{}", n / 2, n % 2)
        }
        75 => "PCIE".into(),
        76 => "PSOC".into(),
        77 => "ARC_FARM".into(),
        78 => "KDMA".into(),
        _ => format!("ENGINE_{id}"),
    }
}

pub fn decode_busy_engines(mask_ext: &[u64; 4]) -> Vec<String> {
    let mut out = Vec::new();
    for (word_idx, &word) in mask_ext.iter().enumerate() {
        if word == 0 {
            continue;
        }
        for bit in 0..64 {
            if (word & (1u64 << bit)) != 0 {
                let id = (word_idx * 64 + bit) as u16;
                out.push(gaudi2_engine_name(id));
            }
        }
    }
    out
}

/// Analyze raw eFuse binning masks (from `cpucp_info`) alongside effective `hw_ip_info` masks.
#[allow(clippy::too_many_arguments)]
pub fn analyze_binning(
    cores: &CoreSummary,
    dram_total_bytes: u64,
    tpc_bin: Option<u64>,
    dec_bin: Option<u64>,
    mme_bin: Option<u64>,
    rot_bin: Option<u32>,
    edma_bin: Option<u8>,
    dram_bin: Option<u8>,
    xbar_bin: Option<u8>,
    sram_bin: Option<u8>,
    mem_repair: Option<u8>,
) -> BinningReport {
    let raw_from_cpucp = tpc_bin.is_some();
    let mut report = BinningReport {
        raw_from_cpucp,
        tpc_binning_mask: tpc_bin,
        decoder_binning_mask: dec_bin,
        mme_binning_mask: mme_bin,
        rot_binning_mask: rot_bin,
        edma_binning_mask: edma_bin,
        dram_binning_mask: dram_bin,
        xbar_binning_mask: xbar_bin,
        sram_binning: sram_bin,
        memory_repair_flag: mem_repair,
        ..Default::default()
    };

    let mut primary_issues: Vec<String> = Vec::new();

    // 1. TPCs (25 physical: 0..23 primary across DCORE0..3, bit 24 = spare DCORE0_TPC6)
    let tpc_primary_faults = tpc_bin.map(|m| m & 0x00ff_ffff).unwrap_or(0);
    let tpc_spare_binned = tpc_bin.map(|m| (m & (1u64 << 24)) != 0).unwrap_or(false);
    let tpc_spare_substituting = tpc_primary_faults != 0 && !tpc_spare_binned;

    for bit in 0..25u32 {
        let (name, dcore, is_spare) = if bit == 24 {
            ("TPC24 (D0_TPC6)".into(), "DCORE0 (Spare)".into(), true)
        } else {
            let dc = bit / 6;
            let inst = bit % 6;
            (format!("TPC{bit:02} (D{dc}_TPC{inst})"), format!("DCORE{dc}"), false)
        };
        let state = if let Some(raw) = tpc_bin {
            let is_binned = (raw & (1u64 << bit)) != 0;
            if is_spare {
                if is_binned {
                    UnitBinState::SpareParked
                } else if tpc_spare_substituting {
                    UnitBinState::SpareSubstituting
                } else if (cores.tpc_enabled_mask & (1u64 << bit)) != 0 {
                    UnitBinState::Active
                } else {
                    UnitBinState::SpareParked
                }
            } else if is_binned {
                UnitBinState::BinnedRemapped
            } else if (cores.tpc_enabled_mask & (1u64 << bit)) != 0 {
                UnitBinState::Active
            } else {
                UnitBinState::Disabled
            }
        } else if (cores.tpc_enabled_mask & (1u64 << bit)) != 0 {
            UnitBinState::Active
        } else if is_spare {
            UnitBinState::SpareParked
        } else {
            UnitBinState::Disabled
        };
        report.tpcs.push(PhysicalUnitStatus {
            bit,
            name,
            dcore,
            is_spare,
            state,
        });
    }

    report.tpc_summary = match tpc_bin {
        Some(0x0100_0000) => {
            "Clean: 0 primary TPCs binned (spare DCORE0_TPC6 / bit 24 parked by default)".into()
        }
        Some(0) => "Clean: 0 TPCs binned (all 25 physical TPCs active)".into(),
        Some(m) if tpc_primary_faults != 0 => {
            let ids = set_bits_list(tpc_primary_faults, 24);
            primary_issues.push(format!("TPC bit(s) {ids}"));
            format!(
                "BINNED: primary TPC bit(s) [{ids}] faulty (mask 0x{m:07x}); spare DCORE0_TPC6 substituted"
            )
        }
        Some(m) => format!("Custom TPC mask 0x{m:07x}"),
        None => format!(
            "Raw mask unavailable (enabled {}/25; 0x{:07x})",
            cores.tpc_enabled_mask.count_ones(),
            cores.tpc_enabled_mask
        ),
    };

    // 2. Video Decoders (10 physical: 0..7 DCORE0..3 DEC0..1, 8 = PCIE_VDEC0, 9 = spare PCIE_VDEC1)
    let dec_primary_faults = dec_bin.map(|m| m & 0x1ff).unwrap_or(0);
    let dec_spare_binned = dec_bin.map(|m| (m & (1u64 << 9)) != 0).unwrap_or(false);
    let dec_spare_substituting = dec_primary_faults != 0 && !dec_spare_binned;

    for bit in 0..10u32 {
        let (name, dcore, is_spare) = match bit {
            0..=7 => (
                format!("VDEC{bit} (D{}_DEC{})", bit / 2, bit % 2),
                format!("DCORE{}", bit / 2),
                false,
            ),
            8 => ("VDEC8 (PCIE_DEC0)".into(), "PCIE".into(), false),
            _ => ("VDEC9 (PCIE_DEC1)".into(), "PCIE (Spare)".into(), true),
        };
        let state = if let Some(raw) = dec_bin {
            let is_binned = (raw & (1u64 << bit)) != 0;
            if is_spare {
                if is_binned {
                    UnitBinState::SpareParked
                } else if dec_spare_substituting {
                    UnitBinState::SpareSubstituting
                } else if (cores.decoder_enabled_mask & (1u32 << bit)) != 0 {
                    UnitBinState::Active
                } else {
                    UnitBinState::SpareParked
                }
            } else if is_binned {
                UnitBinState::BinnedRemapped
            } else if (cores.decoder_enabled_mask & (1u32 << bit)) != 0 {
                UnitBinState::Active
            } else {
                UnitBinState::Disabled
            }
        } else if (cores.decoder_enabled_mask & (1u32 << bit)) != 0 {
            UnitBinState::Active
        } else if is_spare {
            UnitBinState::SpareParked
        } else {
            UnitBinState::Disabled
        };
        report.vdecs.push(PhysicalUnitStatus {
            bit,
            name,
            dcore,
            is_spare,
            state,
        });
    }

    report.vdec_summary = match dec_bin {
        Some(0x200) => {
            "Clean: 0 primary VDECs binned (spare PCIE_VDEC1 / bit 9 parked by default)".into()
        }
        Some(0) => "Clean: 0 VDECs binned (all 10 physical decoders active)".into(),
        Some(m) if dec_primary_faults != 0 => {
            let ids = set_bits_list(dec_primary_faults, 9);
            primary_issues.push(format!("VDEC bit(s) {ids}"));
            format!(
                "BINNED: primary VDEC bit(s) [{ids}] faulty (mask 0x{m:03x}); spare PCIE_VDEC1 substituted"
            )
        }
        Some(m) => format!("Custom VDEC mask 0x{m:03x}"),
        None => format!(
            "Raw mask unavailable (enabled {}/10; 0x{:03x})",
            cores.decoder_enabled_mask.count_ones(),
            cores.decoder_enabled_mask
        ),
    };

    // 3. MMEs (4 physical cores)
    for bit in 0..4u32 {
        let active = (cores.mme_enabled_mask & (1u32 << bit)) != 0;
        report.mmes.push(PhysicalUnitStatus {
            bit,
            name: format!("MME{bit} (D{bit})"),
            dcore: format!("DCORE{bit}"),
            is_spare: false,
            state: if active {
                UnitBinState::Active
            } else {
                UnitBinState::Disabled
            },
        });
    }
    report.mme_summary = match mme_bin {
        Some(0) => format!(
            "Clean: {}/4 MME cores enabled; mme_binning_mask = 0x0 (redundant EU slice 32 parked)",
            cores.mme_enabled_mask.count_ones()
        ),
        Some(m) => {
            primary_issues.push(format!("MME mask 0x{m:x}"));
            format!(
                "MME EU repair mask active: 0x{m:016x} ({}/4 MME cores enabled)",
                cores.mme_enabled_mask.count_ones()
            )
        }
        None => format!("{}/4 MME cores enabled", cores.mme_enabled_mask.count_ones()),
    };

    // 4. EDMAs (8 physical: DCORE0..3 inst 0..1)
    let edma_faults = edma_bin.unwrap_or(0);
    for bit in 0..8u32 {
        let dc = bit / 2;
        let inst = bit % 2;
        let is_binned = (edma_faults & (1u8 << bit)) != 0;
        let active = (cores.edma_enabled_mask & (1u32 << bit)) != 0;
        let state = if is_binned {
            UnitBinState::BinnedRemapped
        } else if active {
            UnitBinState::Active
        } else {
            UnitBinState::Disabled
        };
        report.edmas.push(PhysicalUnitStatus {
            bit,
            name: format!("EDMA{bit} (D{dc}_{inst})"),
            dcore: format!("DCORE{dc}"),
            is_spare: false,
            state,
        });
    }
    report.edma_summary = if edma_faults != 0 {
        let ids = set_bits_list(edma_faults as u64, 8);
        primary_issues.push(format!("EDMA bit(s) {ids}"));
        format!("BINNED: EDMA bit(s) [{ids}] faulty (mask 0x{edma_faults:02x})")
    } else {
        format!(
            "Clean: {}/8 EDMAs active (edma_binning_mask = 0x00)",
            cores.edma_enabled_mask.count_ones()
        )
    };

    // 5. HBM stacks (6 physical × 16 GiB = 96 GiB)
    let hbm_faults = dram_bin.unwrap_or(0);
    let functional_hbms = if dram_total_bytes > 0 {
        (dram_total_bytes / (16 * 1024 * 1024 * 1024)) as u32
    } else {
        6 - hbm_faults.count_ones()
    };
    for bit in 0..6u32 {
        let is_binned = (hbm_faults & (1u8 << bit)) != 0;
        report.hbms.push(PhysicalUnitStatus {
            bit,
            name: format!("HBM{bit}"),
            dcore: format!("Stack {bit} (16 GiB)"),
            is_spare: false,
            state: if is_binned {
                UnitBinState::BinnedRemapped
            } else {
                UnitBinState::Active
            },
        });
    }
    report.hbm_summary = if hbm_faults != 0 {
        let ids = set_bits_list(hbm_faults as u64, 6);
        primary_issues.push(format!("HBM stack(s) {ids}"));
        format!(
            "BINNED: HBM stack(s) [{ids}] isolated ({functional_hbms}/6 stacks, {} GiB)",
            functional_hbms * 16
        )
    } else {
        format!(
            "Clean: all {functional_hbms}/6 HBM stacks active ({} GiB, dram_binning_mask = 0x00)",
            functional_hbms * 16
        )
    };

    // 6. XBAR Edge (4 physical)
    let xbar_faults = xbar_bin.unwrap_or(0);
    for bit in 0..4u32 {
        let is_binned = (xbar_faults & (1u8 << bit)) != 0;
        report.xbars.push(PhysicalUnitStatus {
            bit,
            name: format!("XBAR_EDGE{bit}"),
            dcore: format!("Edge {bit}"),
            is_spare: false,
            state: if is_binned {
                UnitBinState::BinnedRemapped
            } else {
                UnitBinState::Active
            },
        });
    }
    report.xbar_summary = if xbar_faults != 0 {
        let ids = set_bits_list(xbar_faults as u64, 4);
        primary_issues.push(format!("XBAR edge(s) {ids}"));
        format!("BINNED: XBAR edge(s) [{ids}] isolated (0x{xbar_faults:02x})")
    } else {
        "Clean: 4/4 XBAR edges active (xbar_binning_mask = 0x00)".into()
    };

    // 7. SRAM
    report.sram_summary = match sram_bin {
        Some(0) => "Clean: full 48 MiB SRAM functional (sram_binning = 0)".into(),
        Some(1) => {
            primary_issues.push("SRAM lower-half".into());
            "BINNED: lower-half SRAM defective (sram_binning = 1)".into()
        }
        Some(2) => {
            primary_issues.push("SRAM upper-half".into());
            "BINNED: upper-half SRAM defective (sram_binning = 2)".into()
        }
        Some(v) => format!("SRAM binning code {v}"),
        None => "SRAM binning unavailable".into(),
    };

    // 8. Rotators (2 physical)
    let rot_faults = rot_bin.unwrap_or(0);
    for bit in 0..2u32 {
        let is_binned = (rot_faults & (1u32 << bit)) != 0;
        let active = (cores.rotator_enabled_mask & (1u32 << bit)) != 0;
        report.rotators.push(PhysicalUnitStatus {
            bit,
            name: format!("ROT{bit}"),
            dcore: "Common".into(),
            is_spare: false,
            state: if is_binned {
                UnitBinState::BinnedRemapped
            } else if active {
                UnitBinState::Active
            } else {
                UnitBinState::Disabled
            },
        });
    }
    report.rot_summary = if rot_faults != 0 {
        let ids = set_bits_list(rot_faults as u64, 2);
        primary_issues.push(format!("ROT bit(s) {ids}"));
        format!("BINNED: Rotator(s) [{ids}] faulty (0x{rot_faults:x})")
    } else {
        format!(
            "Clean: {}/2 Rotators active (rot_binning_mask = 0x0)",
            cores.rotator_enabled_mask.count_ones()
        )
    };

    if mem_repair.unwrap_or(0) != 0 {
        primary_issues.push(format!("memory_repair_flag=0x{:02x}", mem_repair.unwrap_or(0)));
    }

    report.any_primary_core_binned = !primary_issues.is_empty();
    report.verdict = if !raw_from_cpucp {
        "Partial (signed cpucp_info unavailable — showing effective enabled masks only)".into()
    } else if primary_issues.is_empty() {
        "CLEAN DIE — No primary cores binned or swapped (only default redundant spares parked)"
            .into()
    } else {
        format!("BINNED / REPAIRED — {}", primary_issues.join(", "))
    };

    report
}

fn set_bits_list(mask: u64, width: u32) -> String {
    (0..width)
        .filter(|b| (mask & (1u64 << b)) != 0)
        .map(|b| b.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standard_cores() -> CoreSummary {
        CoreSummary {
            tpc_enabled_mask: 0x00ff_ffff,
            mme_enabled_mask: 0x0f,
            edma_enabled_mask: 0xff,
            decoder_enabled_mask: 0x1ff,
            rotator_enabled_mask: 0x3,
            sched_arc_enabled_mask: 0x3f,
            nic_ports_mask: 0x00ff_ffff,
            ..Default::default()
        }
    }

    #[test]
    fn clean_die_with_parked_spares_reports_clean() {
        let rep = analyze_binning(
            &standard_cores(),
            96 * 1024 * 1024 * 1024,
            Some(0x0100_0000),
            Some(0x200),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
        );
        assert!(!rep.any_primary_core_binned);
        assert!(rep.verdict.starts_with("CLEAN DIE"));
        assert_eq!(rep.tpcs[0].state, UnitBinState::Active);
        assert_eq!(rep.tpcs[24].state, UnitBinState::SpareParked);
        assert_eq!(rep.vdecs[8].state, UnitBinState::Active);
        assert_eq!(rep.vdecs[9].state, UnitBinState::SpareParked);
    }

    #[test]
    fn remapped_primary_tpc_detected_despite_identical_enabled_mask() {
        // Even though tpc_enabled_mask is still 0x00ffffff, raw bit 7 (DCORE1_TPC1) is binned!
        let rep = analyze_binning(
            &standard_cores(),
            96 * 1024 * 1024 * 1024,
            Some(1u64 << 7),
            Some(0x200),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
            Some(0),
        );
        assert!(rep.any_primary_core_binned);
        assert!(rep.verdict.contains("TPC bit(s) 7"));
        assert_eq!(rep.tpcs[7].state, UnitBinState::BinnedRemapped);
        assert_eq!(rep.tpcs[24].state, UnitBinState::SpareSubstituting);
    }

    #[test]
    fn hbm_cluster_binning_detected() {
        let mut cores = standard_cores();
        cores.edma_enabled_mask = 0x7f;
        let rep = analyze_binning(
            &cores,
            80 * 1024 * 1024 * 1024,
            Some(0x0100_0000),
            Some(0x200),
            Some(0),
            Some(0),
            Some(1 << 2),
            Some(1 << 1),
            Some(1 << 1),
            Some(0),
            Some(0),
        );
        assert!(rep.any_primary_core_binned);
        assert_eq!(rep.hbms[1].state, UnitBinState::BinnedRemapped);
        assert_eq!(rep.edmas[2].state, UnitBinState::BinnedRemapped);
        assert_eq!(rep.xbars[1].state, UnitBinState::BinnedRemapped);
    }
}
