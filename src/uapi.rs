//! Linux `habanalabs` DRM/accel UAPI definitions and safe `HL_INFO` ioctl wrappers.
//!
//! Layout sizes and offsets are verified at compile time against the upstream
//! `habanalabs_accel.h` and `cpucp_if.h` kernel ABIs.

use std::fs::{File, OpenOptions};
use std::io;
use std::mem::{size_of, zeroed};
use std::os::fd::AsRawFd;
use std::path::Path;

/// `DRM_IOCTL_HL_INFO = DRM_IOWR(DRM_COMMAND_BASE + 0x00, struct hl_info_args)`
/// (same on x86_64 and aarch64 Linux).
pub const DRM_IOCTL_HL_INFO: u64 = 0xc018_6440;

// HL_INFO_* opcodes
pub const HL_INFO_HW_IP_INFO: u32 = 0;
pub const HL_INFO_HW_EVENTS: u32 = 1;
pub const HL_INFO_DRAM_USAGE: u32 = 2;
pub const HL_INFO_HW_IDLE: u32 = 3;
pub const HL_INFO_DEVICE_STATUS: u32 = 4;
pub const HL_INFO_DEVICE_UTILIZATION: u32 = 6;
pub const HL_INFO_HW_EVENTS_AGGREGATE: u32 = 7;
pub const HL_INFO_CLK_RATE: u32 = 8;
pub const HL_INFO_RESET_COUNT: u32 = 9;
pub const HL_INFO_TIME_SYNC: u32 = 10;
pub const HL_INFO_CS_COUNTERS: u32 = 11;
pub const HL_INFO_PCI_COUNTERS: u32 = 12;
pub const HL_INFO_CLK_THROTTLE_REASON: u32 = 13;
pub const HL_INFO_SYNC_MANAGER: u32 = 14;
pub const HL_INFO_TOTAL_ENERGY: u32 = 15;
pub const HL_INFO_PLL_FREQUENCY: u32 = 16;
pub const HL_INFO_POWER: u32 = 17;
pub const HL_INFO_OPEN_STATS: u32 = 18;
pub const HL_INFO_HABANA_LINK_STATE: u32 = 19;
pub const HL_INFO_DRAM_REPLACED_ROWS: u32 = 21;
pub const HL_INFO_DRAM_PENDING_ROWS: u32 = 22;
pub const HL_INFO_LAST_ERR_OPEN_DEV_TIME: u32 = 23;
pub const HL_INFO_CS_TIMEOUT_EVENT: u32 = 24;
pub const HL_INFO_RAZWI_EVENT: u32 = 25;
pub const HL_INFO_DEV_MEM_ALLOC_PAGE_SIZES: u32 = 26;
pub const HL_INFO_SECURED_ATTESTATION: u32 = 27;
pub const HL_INFO_UNDEFINED_OPCODE_EVENT: u32 = 31;
pub const HL_INFO_PAGE_FAULT_EVENT: u32 = 33;
pub const HL_INFO_FW_GENERIC_REQ: u32 = 35;
pub const HL_INFO_HW_ERR_EVENT: u32 = 36;
pub const HL_INFO_FW_ERR_EVENT: u32 = 37;
pub const HL_INFO_USER_ENGINE_ERR_EVENT: u32 = 38;
pub const HL_INFO_DEV_SIGNED: u32 = 40;
pub const HL_INFO_CONFIG_DRM_ACCEL_ENABLED: u32 = 42;
pub const HL_INFO_MODULE_PARAMS: u32 = 255;

// HL_INFO_FW_GENERIC_REQ sub-opcodes
pub const HL_PASSTHROUGH_VERSIONS: u32 = 0;
pub const HL_GET_P_STATE: u32 = 4;
pub const HL_GET_SUPPORTED_P_STATES: u32 = 5;
pub const HL_GET_POWER_LIMIT_CONSTRAINTS: u32 = 6;

pub const HL_GAUDI2_PLL_MAX: usize = 12;
pub const GAUDI2_PLL_NAMES: [&str; HL_GAUDI2_PLL_MAX] = [
    "CPU", "PCI", "SRAM", "HBM", "NIC", "DMA", "MESH", "MME", "TPC", "IF", "VID", "MSS",
];

pub const VERSION_MAX_LEN: usize = 128;
pub const CARD_NAME_MAX_LEN: usize = 16;
pub const CPUCP_MAX_SENSORS: usize = 128;
pub const CPUCP_HBM_ROW_REPLACE_MAX: usize = 32;
pub const PLL_MAP_LEN: usize = 16;

pub const SEC_PCR_DATA_BUF_SZ: usize = 256;
pub const SEC_PCR_QUOTE_BUF_SZ: usize = 510;
pub const SEC_SIGNATURE_BUF_SZ: usize = 255;
pub const SEC_PUB_DATA_BUF_SZ: usize = 510;
pub const SEC_CERTIFICATE_BUF_SZ: usize = 2046;
pub const SEC_DEV_INFO_BUF_SZ: usize = 5120;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoArgs {
    pub return_pointer: u64,
    pub return_size: u32,
    pub op: u32,
    pub extra: u32,
    pub pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HlInfoHwIpInfo {
    pub sram_base_address: u64,
    pub dram_base_address: u64,
    pub dram_size: u64,
    pub sram_size: u32,
    pub num_of_events: u32,
    pub device_id: u32,
    pub module_id: u32,
    pub decoder_enabled_mask: u32,
    pub first_available_interrupt_id: u16,
    pub server_type: u16,
    pub cpld_version: u32,
    pub psoc_pci_pll_nr: u32,
    pub psoc_pci_pll_nf: u32,
    pub psoc_pci_pll_od: u32,
    pub psoc_pci_pll_div_factor: u32,
    pub tpc_enabled_mask: u8,
    pub dram_enabled: u8,
    pub security_enabled: u8,
    pub mme_master_slave_mode: u8,
    pub cpucp_version: [u8; VERSION_MAX_LEN],
    pub card_name: [u8; CARD_NAME_MAX_LEN],
    pub tpc_enabled_mask_ext: u64,
    pub dram_page_size: u64,
    pub edma_enabled_mask: u32,
    pub number_of_user_interrupts: u16,
    pub interposer_version: u8,
    pub substrate_version: u8,
    pub pdma_user_owned_ch_mask: u64,
    pub device_mem_alloc_default_page_size: u64,
    pub nic_ports_mask: u64,
    pub nic_ports_external_mask: u64,
    pub mme_enabled_mask: u32,
    pub odp_supported: u8,
    pub revision_id: u8,
    pub tpc_interrupt_id: u16,
    pub rotator_enabled_mask: u32,
    pub sched_arc_enabled_mask: u32,
    pub engine_core_interrupt_reg_addr: u64,
    pub reserved_dram_size: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoDramUsage {
    pub dram_free_mem: u64,
    pub ctx_dram_mem: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoHwIdle {
    pub is_idle: u32,
    pub busy_engines_mask: u32,
    pub busy_engines_mask_ext: [u64; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoDeviceStatus {
    pub status: u32,
    pub soft_reset_stall: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoDeviceUtilization {
    pub utilization: u32,
    pub pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoClkRate {
    pub cur_clk_rate_mhz: u32,
    pub max_clk_rate_mhz: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoResetCount {
    pub hard_reset_cnt: u32,
    pub soft_reset_cnt: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoTimeSync {
    pub device_time: u64,
    pub host_time: u64,
    pub tsc_time: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoPciCounters {
    pub rx_throughput: u64,
    pub tx_throughput: u64,
    pub replay_cnt: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoClkThrottle {
    pub clk_throttling_reason: u32,
    pub pad: u32,
    pub clk_throttling_timestamp_us: [u64; 2],
    pub clk_throttling_duration_ns: [u64; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoEnergy {
    pub total_energy_consumption: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlPllFrequencyInfo {
    pub output: [u16; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlOpenStatsInfo {
    pub open_counter: u64,
    pub last_open_period_ms: u64,
    pub is_compute_ctx_active: u8,
    pub compute_ctx_in_release: u8,
    pub compute_ctx_has_mapped_resources: u8,
    pub pad: [u8; 5],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlPowerInfo {
    pub power: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoSyncManager {
    pub first_available_sync_object: u32,
    pub first_available_monitor: u32,
    pub first_available_cq: u32,
    pub reserved: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoCsCounters {
    pub total_out_of_mem_drop_cnt: u64,
    pub ctx_out_of_mem_drop_cnt: u64,
    pub total_parsing_drop_cnt: u64,
    pub ctx_parsing_drop_cnt: u64,
    pub total_queue_full_drop_cnt: u64,
    pub ctx_queue_full_drop_cnt: u64,
    pub total_device_in_reset_drop_cnt: u64,
    pub ctx_device_in_reset_drop_cnt: u64,
    pub total_max_cs_in_flight_drop_cnt: u64,
    pub ctx_max_cs_in_flight_drop_cnt: u64,
    pub total_validation_drop_cnt: u64,
    pub ctx_validation_drop_cnt: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoModuleParams {
    pub tpc_mask: u64,
    pub gaudi_huge_page_optimization: u32,
    pub timeout_locked: u32,
    pub reset_on_lockup: u32,
    pub pldm: u32,
    pub mmu_enable: u32,
    pub clock_gating: u32,
    pub mme_enable: u32,
    pub nic_ports_mask: u32,
    pub dram_enable: u32,
    pub cpu_enable: u32,
    pub reset_pcilink: u32,
    pub config_pll: u32,
    pub cpu_queues_enable: u32,
    pub fw_loading: u32,
    pub heartbeat: u32,
    pub axi_drain: u32,
    pub security_enable: u32,
    pub sram_scrambler_enable: u32,
    pub dram_scrambler_enable: u32,
    pub cache_enabled: u32,
    pub hbm_ecc_enable: u32,
    pub compatibility_mode: u32,
    pub hard_reset_on_fw_events: u32,
    pub decoder_mask: u32,
    pub rotator_mask: u32,
    pub dram_page_scrub: u32,
    pub clock_gating_ext: u32,
    pub fw_loading_ext: u32,
    pub nic_lanes_per_port: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoHabanaLinkState {
    pub up: u8,
    pub port_open: u8,
    pub link_qual: u8,
    pub pad: [u8; 5],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoCsTimeoutEvent {
    pub timestamp: i64,
    pub seq: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HlInfoRazwiEvent {
    pub timestamp: i64,
    pub addr: u64,
    pub engine_id: [u16; 128],
    pub num_of_possible_engines: u16,
    pub flags: u8,
    pub pad: [u8; 5],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HlInfoUndefinedOpcodeEvent {
    pub timestamp: i64,
    pub cb_addr_streams: [[u64; 8]; 4],
    pub cq_addr: u64,
    pub cq_size: u32,
    pub cb_addr_streams_len: u32,
    pub engine_id: u32,
    pub stream_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoHwErrEvent {
    pub timestamp: i64,
    pub event_id: u16,
    pub pad: [u16; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoFwErrEvent {
    pub timestamp: i64,
    pub err_type: u16,
    pub event_id: u16,
    pub pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlInfoEngineErrEvent {
    pub timestamp: i64,
    pub engine_id: u16,
    pub error_count: u16,
    pub pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HlPageFaultInfo {
    pub timestamp: i64,
    pub addr: u64,
    pub engine_id: u16,
    pub pad: [u8; 6],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HlInfoSecAttest {
    pub nonce: u32,
    pub pcr_quote_len: u16,
    pub pub_data_len: u16,
    pub certificate_len: u16,
    pub pcr_num_reg: u8,
    pub pcr_reg_len: u8,
    pub quote_sig_len: u8,
    pub pcr_data: [u8; SEC_PCR_DATA_BUF_SZ],
    pub pcr_quote: [u8; SEC_PCR_QUOTE_BUF_SZ],
    pub quote_sig: [u8; SEC_SIGNATURE_BUF_SZ],
    pub public_data: [u8; SEC_PUB_DATA_BUF_SZ],
    pub certificate: [u8; SEC_CERTIFICATE_BUF_SZ],
    pub pad0: [u8; 2],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HlInfoSigned {
    pub nonce: u32,
    pub pub_data_len: u16,
    pub certificate_len: u16,
    pub info_sig_len: u8,
    pub public_data: [u8; SEC_PUB_DATA_BUF_SZ],
    pub certificate: [u8; SEC_CERTIFICATE_BUF_SZ],
    pub info_sig: [u8; SEC_SIGNATURE_BUF_SZ],
    pub dev_info_len: u16,
    pub dev_info: [u8; SEC_DEV_INFO_BUF_SZ],
    pub pad: [u8; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CpucpSensor {
    pub sensor_type: u32,
    pub flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CpucpSecurityInfo {
    pub config: u8,
    pub keys_num: u8,
    pub revoked_keys: u8,
    pub min_svn: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CpucpInfo {
    pub sensors: [CpucpSensor; CPUCP_MAX_SENSORS],
    pub kernel_version: [u8; VERSION_MAX_LEN],
    pub rot_binning_mask: u32,
    pub card_type: u32,
    pub card_location: u32,
    pub cpld_version: u32,
    pub infineon_version: u32,
    pub fuse_version: [u8; VERSION_MAX_LEN],
    pub thermal_version: [u8; VERSION_MAX_LEN],
    pub cpucp_version: [u8; VERSION_MAX_LEN],
    pub infineon_second_stage_version: u32,
    pub dram_size: u64,
    pub card_name: [u8; CARD_NAME_MAX_LEN],
    pub tpc_binning_mask: u64,
    pub decoder_binning_mask: u64,
    pub sram_binning: u8,
    pub dram_binning_mask: u8,
    pub memory_repair_flag: u8,
    pub edma_binning_mask: u8,
    pub xbar_binning_mask: u8,
    pub interposer_version: u8,
    pub substrate_version: u8,
    pub eq_health_check_supported: u8,
    pub sec_info: CpucpSecurityInfo,
    pub cpld_timestamp: u32,
    pub pll_map: [u8; PLL_MAP_LEN],
    pub mme_binning_mask: u64,
    pub fw_os_version: [u8; VERSION_MAX_LEN],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CpucpHbmRowInfo {
    pub hbm_idx: u8,
    pub pc: u8,
    pub sid: u8,
    pub bank_idx: u8,
    pub row_addr: u16,
    pub replaced_row_cause: u8,
    pub pad: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CpucpHbmRowReplacedRowsInfo {
    pub num_replaced_rows: u16,
    pub pad: [u8; 6],
    pub replaced_rows: [CpucpHbmRowInfo; CPUCP_HBM_ROW_REPLACE_MAX],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CpucpPowerLimitConstraints {
    pub min_limit: u32,
    pub max_limit: u32,
}

// Compile-time ABI layout verification against Linux habanalabs headers.
const _: () = {
    assert!(size_of::<HlInfoArgs>() == 24);
    assert!(size_of::<HlInfoHwIpInfo>() == 304);
    assert!(size_of::<HlInfoModuleParams>() == 128);
    assert!(size_of::<HlInfoSecAttest>() == 3592);
    assert!(size_of::<HlInfoSigned>() == 7944);
    assert!(size_of::<CpucpInfo>() == 1768);
    assert!(size_of::<CpucpHbmRowReplacedRowsInfo>() == 8 + 32 * 8);
    assert!(size_of::<HlInfoRazwiEvent>() == 280);
    assert!(size_of::<HlInfoUndefinedOpcodeEvent>() == 288);
};

unsafe extern "C" {
    fn ioctl(fd: i32, request: usize, ...) -> i32;
}

/// Safe wrapper around a non-exclusive `/dev/accel/accel_controlD*` (or `/dev/hl_controlD*`) handle.
pub struct ControlDevice {
    file: File,
}

impl ControlDevice {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        Ok(Self { file })
    }

    pub fn info_raw(&self, op: u32, buf: &mut [u8], extra: u32) -> io::Result<u32> {
        let mut args = HlInfoArgs {
            return_pointer: buf.as_mut_ptr() as u64,
            return_size: buf.len() as u32,
            op,
            extra,
            pad: 0,
        };
        let rc = unsafe {
            ioctl(
                self.file.as_raw_fd(),
                DRM_IOCTL_HL_INFO as usize,
                &mut args as *mut HlInfoArgs,
            )
        };
        if rc < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(args.extra)
        }
    }

    pub fn info_struct<T>(&self, op: u32, extra: u32) -> io::Result<T> {
        let mut val: T = unsafe { zeroed() };
        let bytes = unsafe {
            std::slice::from_raw_parts_mut(&mut val as *mut T as *mut u8, size_of::<T>())
        };
        self.info_raw(op, bytes, extra)?;
        Ok(val)
    }

    pub fn info_boxed<T>(&self, op: u32, extra: u32) -> io::Result<Box<T>> {
        let mut val: Box<T> = Box::new(unsafe { zeroed() });
        let bytes = unsafe {
            std::slice::from_raw_parts_mut(val.as_mut() as *mut T as *mut u8, size_of::<T>())
        };
        self.info_raw(op, bytes, extra)?;
        Ok(val)
    }
}

pub fn cstr_from_bytes(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).trim().to_string()
}

pub fn decode_cpucp_info(raw: &[u8]) -> Option<CpucpInfo> {
    if raw.len() < size_of::<CpucpInfo>() {
        return None;
    }
    let mut info: CpucpInfo = unsafe { zeroed() };
    unsafe {
        std::ptr::copy_nonoverlapping(
            raw.as_ptr(),
            &mut info as *mut CpucpInfo as *mut u8,
            size_of::<CpucpInfo>(),
        );
    }
    Some(info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn cpucp_info_offsets_match_kernel() {
        assert_eq!(offset_of!(CpucpInfo, rot_binning_mask), 1152);
        assert_eq!(offset_of!(CpucpInfo, dram_size), 1560);
        assert_eq!(offset_of!(CpucpInfo, tpc_binning_mask), 1584);
        assert_eq!(offset_of!(CpucpInfo, decoder_binning_mask), 1592);
        assert_eq!(offset_of!(CpucpInfo, sram_binning), 1600);
        assert_eq!(offset_of!(CpucpInfo, dram_binning_mask), 1601);
        assert_eq!(offset_of!(CpucpInfo, memory_repair_flag), 1602);
        assert_eq!(offset_of!(CpucpInfo, edma_binning_mask), 1603);
        assert_eq!(offset_of!(CpucpInfo, xbar_binning_mask), 1604);
        assert_eq!(offset_of!(CpucpInfo, mme_binning_mask), 1632);
    }
}
