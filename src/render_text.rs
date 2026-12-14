//! CPU-Z style structured ANSI / plain-text renderer for both CLI output and TUI viewports.

use crate::model::*;

/// Fixed-width rows shared by the TUI and interactive CLI report.
pub const ASCII_LOGO: [&str; 3] = [" =====//  ", "   ///    ", " //=====  "];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Fleet = 0,
    Asic = 1,
    Binning = 2,
    Clocks = 3,
    Memory = 4,
    Sensors = 5,
    Eeprom = 6,
    Firmware = 7,
    PcieNet = 8,
    Health = 9,
}

impl Tab {
    pub const ALL: [Tab; 10] = [
        Tab::Fleet,
        Tab::Asic,
        Tab::Binning,
        Tab::Clocks,
        Tab::Memory,
        Tab::Sensors,
        Tab::Eeprom,
        Tab::Firmware,
        Tab::PcieNet,
        Tab::Health,
    ];

    pub const DEVICE_TABS: [Tab; 9] = [
        Tab::Asic,
        Tab::Binning,
        Tab::Clocks,
        Tab::Memory,
        Tab::Sensors,
        Tab::Eeprom,
        Tab::Firmware,
        Tab::PcieNet,
        Tab::Health,
    ];

    pub fn key(self) -> char {
        match self {
            Tab::Fleet => '0',
            Tab::Asic => '1',
            Tab::Binning => '2',
            Tab::Clocks => '3',
            Tab::Memory => '4',
            Tab::Sensors => '5',
            Tab::Eeprom => '6',
            Tab::Firmware => '7',
            Tab::PcieNet => '8',
            Tab::Health => '9',
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Tab::Fleet => "Fleet",
            Tab::Asic => "ASIC",
            Tab::Binning => "Binning",
            Tab::Clocks => "Clocks",
            Tab::Memory => "Memory",
            Tab::Sensors => "Sensors",
            Tab::Eeprom => "EEPROM",
            Tab::Firmware => "Firmware",
            Tab::PcieNet => "PCIe/Net",
            Tab::Health => "Health",
        }
    }

    pub fn from_name(s: &str) -> Option<Tab> {
        match s.to_ascii_lowercase().as_str() {
            "0" | "fleet" | "summary" => Some(Tab::Fleet),
            "1" | "asic" | "core" | "cpu" => Some(Tab::Asic),
            "2" | "binning" | "die" | "cores" => Some(Tab::Binning),
            "3" | "clocks" | "pll" | "plls" => Some(Tab::Clocks),
            "4" | "memory" | "hbm" | "sram" => Some(Tab::Memory),
            "5" | "sensors" | "power" | "thermal" | "temp" => Some(Tab::Sensors),
            "6" | "eeprom" | "board" | "fru" => Some(Tab::Eeprom),
            "7" | "firmware" | "fw" | "sec" | "security" | "tpm" => Some(Tab::Firmware),
            "8" | "pcie" | "net" | "network" | "nic" | "roce" => Some(Tab::PcieNet),
            "9" | "health" | "driver" | "errors" => Some(Tab::Health),
            _ => None,
        }
    }
}

pub struct Palette {
    pub color: bool,
}

impl Palette {
    pub fn new(color: bool) -> Self {
        Self { color }
    }
    fn c(&self, code: &'static str) -> &'static str {
        if self.color { code } else { "" }
    }
    pub fn reset(&self) -> &'static str { self.c("\x1b[0m") }
    pub fn dim(&self) -> &'static str { self.c("\x1b[2m") }
    pub fn cyan(&self) -> &'static str { self.c("\x1b[36m") }
    pub fn bcyan(&self) -> &'static str { self.c("\x1b[1;36m") }
    pub fn green(&self) -> &'static str { self.c("\x1b[1;32m") }
    pub fn yellow(&self) -> &'static str { self.c("\x1b[1;33m") }
    pub fn red(&self) -> &'static str { self.c("\x1b[1;31m") }
    pub fn white(&self) -> &'static str { self.c("\x1b[1;37m") }
}

fn section_header(lines: &mut Vec<String>, p: &Palette, title: &str) {
    lines.push(format!(
        "{}┌─ {}{}{} {}{}{}",
        p.cyan(),
        p.bcyan(),
        title,
        p.reset(),
        p.cyan(),
        "─".repeat(66usize.saturating_sub(title.chars().count())),
        p.reset()
    ));
}

fn section_footer(lines: &mut Vec<String>, p: &Palette) {
    lines.push(format!("{}└{}{}", p.cyan(), "─".repeat(70), p.reset()));
}

fn kv(lines: &mut Vec<String>, p: &Palette, key: &str, val: impl AsRef<str>) {
    lines.push(format!(
        "{}│{} {}{:<25}{} {}",
        p.cyan(),
        p.reset(),
        p.dim(),
        key,
        p.reset(),
        val.as_ref()
    ));
}

fn raw_line(lines: &mut Vec<String>, p: &Palette, text: impl AsRef<str>) {
    lines.push(format!("{}│{} {}", p.cyan(), p.reset(), text.as_ref()));
}

pub fn fmt_bytes(b: u64) -> String {
    const GIB: u64 = 1024 * 1024 * 1024;
    const MIB: u64 = 1024 * 1024;
    const KIB: u64 = 1024;
    if b >= GIB && b.is_multiple_of(GIB) {
        format!("{} GiB", b / GIB)
    } else if b >= GIB {
        format!("{:.2} GiB", b as f64 / GIB as f64)
    } else if b >= MIB && b.is_multiple_of(MIB) {
        format!("{} MiB", b / MIB)
    } else if b >= MIB {
        format!("{:.2} MiB", b as f64 / MIB as f64)
    } else if b >= KIB {
        format!("{} KiB", b / KIB)
    } else {
        format!("{b} B")
    }
}

pub fn render_tab_lines(host: &HostSnapshot, dev_idx: usize, tab: Tab, color: bool) -> Vec<String> {
    let p = Palette::new(color);
    let mut lines = Vec::new();
    if tab == Tab::Fleet {
        render_fleet(&mut lines, &p, host);
        return lines;
    }
    let Some(d) = host.devices.get(dev_idx) else {
        lines.push("No Gaudi devices detected.".to_string());
        return lines;
    };
    if let Some(err) = &d.control_access_error {
        lines.push(format!("{}[!] {}{}", p.yellow(), err, p.reset()));
    }
    match tab {
        Tab::Fleet => render_fleet(&mut lines, &p, host),
        Tab::Asic => render_asic(&mut lines, &p, d),
        Tab::Binning => render_binning(&mut lines, &p, d),
        Tab::Clocks => render_clocks(&mut lines, &p, d),
        Tab::Memory => render_memory(&mut lines, &p, d),
        Tab::Sensors => render_sensors(&mut lines, &p, d),
        Tab::Eeprom => render_eeprom(&mut lines, &p, d),
        Tab::Firmware => render_firmware(&mut lines, &p, d),
        Tab::PcieNet => render_pcie_net(&mut lines, &p, d),
        Tab::Health => render_health(&mut lines, &p, d),
    }
    lines
}

pub fn render_full_report(
    host: &HostSnapshot,
    tab_filter: Option<Tab>,
    color: bool,
    is_tty: bool,
) -> String {
    let p = Palette::new(color);
    let mut out = Vec::new();
    let rule = format!("{}{}{}", p.bcyan(), "═".repeat(72), p.reset());
    let name = format!("{}GAUDI2-Z{}", p.white(), p.reset());
    let system = format!(
        "Host: {}{}{}  Kernel: {}",
        p.bcyan(), host.hostname, p.reset(), host.kernel_release
    );
    let units = format!(
        "Units: {}{}{}  [{}]",
        p.green(), host.devices.len(), p.reset(), host.timestamp_utc
    );
    if is_tty {
        let title = format!("{name} v{}", env!("CARGO_PKG_VERSION"));
        for (mark, text) in ASCII_LOGO.into_iter().zip([title, system, units]) {
            out.push(format!("{}{mark}{}{text}", p.bcyan(), p.reset()));
        }
    } else {
        out.push(rule.clone());
        out.push(format!(" {name}  {system}  {units}"));
    }
    out.push(rule);

    if host.devices.is_empty() {
        out.push("No Habana / Intel Gaudi accelerators found under /sys/class/accel or /sys/class/habanalabs.".into());
        return out.join("\n") + "\n";
    }

    if tab_filter == Some(Tab::Fleet) || (tab_filter.is_none() && host.devices.len() > 1) {
        out.extend(render_tab_lines(host, 0, Tab::Fleet, color));
        out.push(String::new());
    }
    if tab_filter == Some(Tab::Fleet) {
        return out.join("\n") + "\n";
    }

    for (idx, d) in host.devices.iter().enumerate() {
        out.push(format!(
            "{}▶ UNIT #{} — {} ({})  [{} | Mod {} | {}]{}",
            p.white(),
            d.index,
            d.card_name,
            d.pci_bdf,
            d.accel_name,
            d.module_id
                .map(|m| m.to_string())
                .unwrap_or_else(|| "-".into()),
            d.status_sysfs,
            p.reset()
        ));
        let tabs: &[Tab] = match tab_filter.as_ref() {
            Some(t) => std::slice::from_ref(t),
            None => &Tab::DEVICE_TABS,
        };
        for &t in tabs {
            out.extend(render_tab_lines(host, idx, t, color));
        }
        out.push(String::new());
    }

    out.join("\n") + "\n"
}

fn max_onchip_temp(d: &DeviceSnapshot) -> Option<f64> {
    d.hwmon
        .as_ref()?
        .temps
        .iter()
        .filter(|t| t.group == "On-Die" || t.index <= 4)
        .map(|t| t.input_c)
        .reduce(f64::max)
}

fn render_fleet(lines: &mut Vec<String>, p: &Palette, host: &HostSnapshot) {
    section_header(lines, p, "MULTI-GAUDI FLEET OVERVIEW");
    raw_line(
        lines,
        p,
        format!(
            "{}{:<4} {:<13} {:<7} {:<4} {:<11} {:<7} {:<8} {:<8} {:<6} {:<10} {}{}",
            p.white(),
            "IDX",
            "PCI BDF",
            "CARD",
            "MOD",
            "STATUS",
            "DIE °C",
            "POWER",
            "MME MHz",
            "UTIL",
            "NIC UP",
            "BINNING",
            p.reset()
        ),
    );
    raw_line(lines, p, "─".repeat(96));
    for d in &host.devices {
        let temp = max_onchip_temp(d)
            .map(|t| format!("{t:.1}°C"))
            .unwrap_or_else(|| "-".into());
        let pwr = d
            .power_cur_mw
            .map(|mw| format!("{:.1}W", mw as f64 / 1000.0))
            .unwrap_or_else(|| "-".into());
        let clk = d
            .clk_cur_mhz
            .map(|c| format!("{c}"))
            .unwrap_or_else(|| "-".into());
        let util = d
            .utilization_pct
            .map(|u| format!("{u}%"))
            .unwrap_or_else(|| "-".into());
        let mod_id = d
            .module_id
            .map(|m| m.to_string())
            .unwrap_or_else(|| "-".into());
        let links = format!("{}/{}", d.network.ports_up, d.network.ports_total);
        let bin = if !d.binning.raw_from_cpucp {
            "PARTIAL".into()
        } else if d.binning.any_primary_core_binned {
            format!("{}BINNED{}", p.red(), p.reset())
        } else {
            format!("{}CLEAN{}", p.green(), p.reset())
        };
        raw_line(
            lines,
            p,
            format!(
                "#{:<3} {:<13} {:<7} {:<4} {:<11} {:<7} {:<8} {:<8} {:<6} {:<10} {}",
                d.index,
                d.pci_bdf,
                d.card_name,
                mod_id,
                d.status_sysfs,
                temp,
                pwr,
                clk,
                util,
                links,
                bin
            ),
        );
    }
    section_footer(lines, p);
}

fn render_asic(lines: &mut Vec<String>, p: &Palette, d: &DeviceSnapshot) {
    section_header(lines, p, "PROCESSOR / ASIC IDENTITY");
    kv(
        lines,
        p,
        "Model / Architecture",
        format!(
            "{}{}{} ({})",
            p.white(),
            pci_device_display_name(d.device_id),
            p.reset(),
            d.device_type_sysfs
        ),
    );
    kv(
        lines,
        p,
        "Card Name / Form Factor",
        format!(
            "{}  |  {}  |  Module ID: {}",
            d.card_name,
            d.card_type.map(card_type_name).unwrap_or("Unknown"),
            d.module_id
                .map(|m| m.to_string())
                .unwrap_or_else(|| "N/A".into())
        ),
    );
    kv(
        lines,
        p,
        "PCI ID / Stepping",
        format!(
            "Vendor 0x{:04x}  Device 0x{:04x}  Subsys 0x{:04x}:0x{:04x}  Rev 0x{:02x}",
            d.vendor_id, d.device_id, d.subsys_vendor_id, d.subsys_device_id, d.revision_id
        ),
    );
    kv(lines, p, "PCI Bus Address", format!("{} ({})", d.pci_bdf, d.accel_name));
    kv(
        lines,
        p,
        "Server Topology",
        d.server_type
            .map(|s| format!("{} (id={s})", server_type_name(s)))
            .unwrap_or_else(|| "N/A".into()),
    );
    kv(lines, p, "Silicon Fuse ID", &d.fuse_version);
    kv(
        lines,
        p,
        "Package Versions",
        format!(
            "Interposer Rev: {}  |  Substrate Rev: {}",
            d.interposer_version
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".into()),
            d.substrate_version
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".into())
        ),
    );
    section_footer(lines, p);

    section_header(lines, p, "COMPUTE TOPOLOGY & LIVE OPERATING POINT");
    kv(
        lines,
        p,
        "TPC Cores (VLIW SIMD)",
        format!(
            "{}/25 enabled (24 active + 1 redundant spare)  [mask 0x{:07x}]",
            d.cores.tpc_enabled_mask.count_ones(),
            d.cores.tpc_enabled_mask
        ),
    );
    kv(
        lines,
        p,
        "MME Cores (Matrix)",
        format!(
            "{}/4 physical cores  [mask 0x{:x}]  Master/Slave: {}",
            d.cores.mme_enabled_mask.count_ones(),
            d.cores.mme_enabled_mask,
            d.mme_master_slave_mode
                .map(|b| if b { "Enabled (2x2)" } else { "Disabled" })
                .unwrap_or("N/A")
        ),
    );
    kv(
        lines,
        p,
        "DMA / Media / ARCs",
        format!(
            "EDMA: {}/8  |  VDEC: {}/10  |  Rotators: {}/2  |  Sched ARCs: {}/6",
            d.cores.edma_enabled_mask.count_ones(),
            d.cores.decoder_enabled_mask.count_ones(),
            d.cores.rotator_enabled_mask.count_ones(),
            d.cores.sched_arc_enabled_mask.count_ones()
        ),
    );
    kv(
        lines,
        p,
        "Integrated RoCE NICs",
        format!(
            "{}/24 ports enabled ({} external, {} link UP)",
            d.cores.nic_ports_mask.count_ones(),
            d.cores.nic_ports_external_mask.count_ones(),
            d.network.ports_up
        ),
    );
    let bin_badge = if !d.binning.raw_from_cpucp {
        format!("{}{}{}", p.yellow(), d.binning.verdict, p.reset())
    } else if d.binning.any_primary_core_binned {
        format!("{}{}{}", p.red(), d.binning.verdict, p.reset())
    } else {
        format!("{}{}{}", p.green(), d.binning.verdict, p.reset())
    };
    kv(lines, p, "Silicon Binning Verdict", bin_badge);

    let status_str = d
        .status_code
        .map(device_status_name)
        .unwrap_or(d.status_sysfs.as_str());
    let idle_str = match d.is_idle {
        Some(true) => format!("{}Idle{}", p.green(), p.reset()),
        Some(false) => format!(
            "{}Busy ({}){}",
            p.yellow(),
            d.busy_engines.join(", "),
            p.reset()
        ),
        None => "N/A".into(),
    };
    kv(
        lines,
        p,
        "Status / Activity",
        format!(
            "{}  |  {}  |  Utilization: {}",
            status_str,
            idle_str,
            d.utilization_pct
                .map(|u| format!("{u}%"))
                .unwrap_or_else(|| "N/A".into())
        ),
    );
    kv(
        lines,
        p,
        "Clocks (Current / Max)",
        format!(
            "MME: {} / {} MHz  |  TPC: {} MHz  |  HBM: {} MHz  |  P-State: {}",
            d.clk_cur_mhz
                .map(|c| c.to_string())
                .unwrap_or_else(|| "-".into()),
            d.clk_max_mhz
                .map(|c| c.to_string())
                .unwrap_or_else(|| "-".into()),
            d.plls
                .iter()
                .find(|x| x.name == "TPC")
                .map(|x| x.outputs_mhz[0].to_string())
                .unwrap_or_else(|| "-".into()),
            d.plls
                .iter()
                .find(|x| x.name == "HBM")
                .map(|x| x.outputs_mhz[0].to_string())
                .unwrap_or_else(|| "-".into()),
            d.current_p_state
                .map(|ps| format!("P{ps}"))
                .unwrap_or_else(|| "-".into())
        ),
    );
    kv(
        lines,
        p,
        "Power / Die Temp",
        format!(
            "{} / {} cap  |  Max Die: {}",
            d.power_cur_mw
                .map(|w| format!("{:.2} W", w as f64 / 1000.0))
                .unwrap_or_else(|| "-".into()),
            d.power_max_cap_mw
                .map(|w| format!("{:.0} W", w as f64 / 1000.0))
                .unwrap_or_else(|| "-".into()),
            max_onchip_temp(d)
                .map(|t| format!("{t:.1} °C"))
                .unwrap_or_else(|| "-".into())
        ),
    );
    kv(
        lines,
        p,
        "HBM / On-Die SRAM",
        format!(
            "HBM: {} total ({} free)  |  SRAM: {}  |  ODP: {}",
            fmt_bytes(d.memory.dram_total_bytes),
            d.memory
                .dram_free_bytes
                .map(fmt_bytes)
                .unwrap_or_else(|| "-".into()),
            fmt_bytes(d.memory.sram_size_bytes as u64),
            d.odp_supported
                .map(|b| if b { "Yes" } else { "No" })
                .unwrap_or("-")
        ),
    );
    section_footer(lines, p);
}

fn state_badge(p: &Palette, st: UnitBinState) -> String {
    match st {
        UnitBinState::Active => format!("{}■{}", p.green(), p.reset()),
        UnitBinState::SpareParked => format!("{}◇{}", p.cyan(), p.reset()),
        UnitBinState::SpareSubstituting => format!("{}◆{}", p.yellow(), p.reset()),
        UnitBinState::BinnedRemapped => format!("{}✖{}", p.red(), p.reset()),
        UnitBinState::Disabled => format!("{}·{}", p.dim(), p.reset()),
    }
}

fn render_binning(lines: &mut Vec<String>, p: &Palette, d: &DeviceSnapshot) {
    let b = &d.binning;
    section_header(lines, p, "SILICON BINNING & REDUNDANCY (RAW EFUSE CPUCP_INFO)");
    let badge = if !b.raw_from_cpucp {
        format!("{}{}{}", p.yellow(), b.verdict, p.reset())
    } else if b.any_primary_core_binned {
        format!("{}{}{}", p.red(), b.verdict, p.reset())
    } else {
        format!("{}{}{}", p.green(), b.verdict, p.reset())
    };
    kv(lines, p, "Overall Verdict", badge);
    kv(
        lines,
        p,
        "Raw Mask Source",
        if b.raw_from_cpucp {
            "Signed live cpucp_info (HL_INFO_DEV_SIGNED / eFuse-derived)"
        } else {
            "Unavailable (fallback to effective hw_ip_info masks)"
        },
    );
    kv(
        lines,
        p,
        "tpc_binning_mask",
        format!(
            "{}  →  {}",
            b.tpc_binning_mask
                .map(|m| format!("0x{m:016x}"))
                .unwrap_or_else(|| "N/A".into()),
            b.tpc_summary
        ),
    );
    kv(
        lines,
        p,
        "decoder_binning_mask",
        format!(
            "{}  →  {}",
            b.decoder_binning_mask
                .map(|m| format!("0x{m:016x}"))
                .unwrap_or_else(|| "N/A".into()),
            b.vdec_summary
        ),
    );
    kv(
        lines,
        p,
        "mme_binning_mask",
        format!(
            "{}  →  {}",
            b.mme_binning_mask
                .map(|m| format!("0x{m:016x}"))
                .unwrap_or_else(|| "N/A".into()),
            b.mme_summary
        ),
    );
    kv(
        lines,
        p,
        "dram_binning_mask",
        format!(
            "{}  →  {}",
            b.dram_binning_mask
                .map(|m| format!("0x{m:02x}"))
                .unwrap_or_else(|| "N/A".into()),
            b.hbm_summary
        ),
    );
    kv(
        lines,
        p,
        "edma_binning_mask",
        format!(
            "{}  →  {}",
            b.edma_binning_mask
                .map(|m| format!("0x{m:02x}"))
                .unwrap_or_else(|| "N/A".into()),
            b.edma_summary
        ),
    );
    kv(
        lines,
        p,
        "xbar_binning_mask",
        format!(
            "{}  →  {}",
            b.xbar_binning_mask
                .map(|m| format!("0x{m:02x}"))
                .unwrap_or_else(|| "N/A".into()),
            b.xbar_summary
        ),
    );
    kv(
        lines,
        p,
        "sram_binning",
        format!(
            "{}  →  {}",
            b.sram_binning
                .map(|m| format!("0x{m:02x}"))
                .unwrap_or_else(|| "N/A".into()),
            b.sram_summary
        ),
    );
    kv(
        lines,
        p,
        "rot_binning_mask",
        format!(
            "{}  →  {}",
            b.rot_binning_mask
                .map(|m| format!("0x{m:08x}"))
                .unwrap_or_else(|| "N/A".into()),
            b.rot_summary
        ),
    );
    kv(
        lines,
        p,
        "memory_repair_flag",
        b.memory_repair_flag
            .map(|f| format!("0x{f:02x} ({})", if f == 0 { "None" } else { "Repair flagged" }))
            .unwrap_or_else(|| "N/A".into()),
    );
    section_footer(lines, p);

    section_header(lines, p, "PHYSICAL DIE MAP  [■ Active  ◇ Spare Parked  ◆ Spare Active  ✖ Binned]");
    for dc in 0..4usize {
        let mut row = format!("DCORE{dc} TPCs : ");
        for inst in 0..6usize {
            let u = &b.tpcs[dc * 6 + inst];
            row.push_str(&format!("{} TPC{:<2}  ", state_badge(p, u.state), u.bit));
        }
        if dc == 0
            && let Some(spare) = b.tpcs.get(24)
        {
            row.push_str(&format!(
                "| {} TPC24 (Spare)",
                state_badge(p, spare.state)
            ));
        }
        raw_line(lines, p, row);
    }

    let mme_row: String = b
        .mmes
        .iter()
        .map(|u| format!("{} MME{}", state_badge(p, u.state), u.bit))
        .collect::<Vec<_>>()
        .join("   ");
    raw_line(lines, p, format!("MME Cores   : {mme_row}"));

    let edma_row: String = b
        .edmas
        .iter()
        .map(|u| format!("{} EDMA{}", state_badge(p, u.state), u.bit))
        .collect::<Vec<_>>()
        .join("  ");
    raw_line(lines, p, format!("EDMA Engines: {edma_row}"));

    let hbm_row: String = b
        .hbms
        .iter()
        .map(|u| format!("{} HBM{}", state_badge(p, u.state), u.bit))
        .collect::<Vec<_>>()
        .join("   ");
    raw_line(lines, p, format!("HBM2E Stacks: {hbm_row}"));

    let vdec_row: String = b
        .vdecs
        .iter()
        .map(|u| {
            let tag = if u.is_spare {
                format!("D{}(Sp)", u.bit)
            } else {
                format!("D{}", u.bit)
            };
            format!("{} {tag}", state_badge(p, u.state))
        })
        .collect::<Vec<_>>()
        .join("  ");
    raw_line(lines, p, format!("VDEC Engines: {vdec_row}"));

    let xbar_row: String = b
        .xbars
        .iter()
        .map(|u| format!("{} XBAR{}", state_badge(p, u.state), u.bit))
        .collect::<Vec<_>>()
        .join("   ");
    let rot_row: String = b
        .rotators
        .iter()
        .map(|u| format!("{} ROT{}", state_badge(p, u.state), u.bit))
        .collect::<Vec<_>>()
        .join("   ");
    raw_line(lines, p, format!("XBAR / ROT  : {xbar_row}   |   {rot_row}"));
    section_footer(lines, p);
}

fn render_clocks(lines: &mut Vec<String>, p: &Palette, d: &DeviceSnapshot) {
    section_header(lines, p, "CLOCK DOMAIN SUMMARY & P-STATES");
    kv(
        lines,
        p,
        "Device Clock (MME PLL)",
        format!(
            "Current: {} MHz  |  Max Cap: {} MHz",
            d.clk_cur_mhz
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".into()),
            d.clk_max_mhz
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".into())
        ),
    );
    let mut ps_sorted = d.supported_p_states.clone();
    ps_sorted.sort();
    let ps_list = if ps_sorted.is_empty() {
        "N/A".into()
    } else {
        ps_sorted
            .iter()
            .map(|v| format!("P{v}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    kv(
        lines,
        p,
        "Performance States",
        format!(
            "Active: {}  |  Supported: [{}]",
            d.current_p_state
                .map(|v| format!("P{v}"))
                .unwrap_or_else(|| "N/A".into()),
            ps_list
        ),
    );
    if let Some(th) = &d.throttle {
        let active = match (th.power_active, th.thermal_active) {
            (false, false) => format!("{}None{}", p.green(), p.reset()),
            (true, false) => format!("{}POWER THROTTLE ACTIVE{}", p.yellow(), p.reset()),
            (false, true) => format!("{}THERMAL THROTTLE ACTIVE{}", p.red(), p.reset()),
            (true, true) => format!("{}POWER + THERMAL ACTIVE{}", p.red(), p.reset()),
        };
        kv(lines, p, "Clock Throttling", active);
        kv(
            lines,
            p,
            "Cumulative Throttle Time",
            format!(
                "Power: {:.3} s ({} ns)  |  Thermal: {:.3} s ({} ns)",
                th.power_duration_ns as f64 / 1e9,
                th.power_duration_ns,
                th.thermal_duration_ns as f64 / 1e9,
                th.thermal_duration_ns
            ),
        );
    }
    if let Some(pp) = &d.psoc_pci_pll {
        kv(
            lines,
            p,
            "PSOC PCI PLL Dividers",
            format!("NR={}  NF={}  OD={}  DIV_FACTOR={}", pp.nr, pp.nf, pp.od, pp.div_factor),
        );
    }
    if let Some(pm) = &d.pll_map_hex {
        kv(lines, p, "Firmware PLL Map", format!("0x{pm}"));
    }
    section_footer(lines, p);

    section_header(lines, p, "ALL 12 HARDWARE PLLs (MHz PER DIVIDER OUTPUT)");
    raw_line(
        lines,
        p,
        format!(
            "{}{:<6} {:<10} {:>10} {:>10} {:>10} {:>10}{}",
            p.white(),
            "IDX",
            "DOMAIN",
            "OUT[0]",
            "OUT[1]",
            "OUT[2]",
            "OUT[3]",
            p.reset()
        ),
    );
    raw_line(lines, p, "─".repeat(62));
    for pll in &d.plls {
        raw_line(
            lines,
            p,
            format!(
                "{:<6} {}{:<10}{} {:>7} MHz {:>7} MHz {:>7} MHz {:>7} MHz",
                pll.index,
                p.bcyan(),
                pll.name,
                p.reset(),
                pll.outputs_mhz[0],
                pll.outputs_mhz[1],
                pll.outputs_mhz[2],
                pll.outputs_mhz[3]
            ),
        );
    }
    section_footer(lines, p);
}

fn render_memory(lines: &mut Vec<String>, p: &Palette, d: &DeviceSnapshot) {
    let m = &d.memory;
    section_header(lines, p, "HBM2E & ON-DIE SRAM SUBSYSTEM");
    kv(
        lines,
        p,
        "HBM Total Capacity",
        format!(
            "{}  ({} stacks × 16 GiB, enabled={})",
            fmt_bytes(m.dram_total_bytes),
            m.dram_total_bytes / (16 * 1024 * 1024 * 1024),
            m.dram_enabled
        ),
    );
    kv(
        lines,
        p,
        "User / Reserved HBM",
        format!(
            "User: {}  |  Driver/FW Reserved: {}",
            fmt_bytes(m.dram_user_bytes),
            fmt_bytes(m.dram_reserved_bytes)
        ),
    );
    if let Some(free) = m.dram_free_bytes {
        let used = m.dram_user_bytes.saturating_sub(free);
        kv(
            lines,
            p,
            "HBM Usage (Live)",
            format!(
                "Used: {}  |  Free: {}  |  Ctx Used: {}",
                fmt_bytes(used),
                fmt_bytes(free),
                fmt_bytes(m.dram_ctx_used_bytes.unwrap_or(0))
            ),
        );
    }
    kv(
        lines,
        p,
        "HBM Page Geometry",
        format!(
            "Page Size: {}  |  Default Alloc: {}  |  Order Mask: {}",
            fmt_bytes(m.dram_page_size_bytes),
            fmt_bytes(m.dram_default_alloc_page_bytes),
            m.alloc_page_order_mask
                .map(|x| format!("0x{x:x}"))
                .unwrap_or_else(|| "N/A".into())
        ),
    );
    kv(
        lines,
        p,
        "HBM DMMU Base VA",
        format!("0x{:016x}", m.dram_base_addr),
    );
    kv(
        lines,
        p,
        "On-Die Shared SRAM",
        format!(
            "{}  @  0x{:016x}",
            fmt_bytes(m.sram_size_bytes as u64),
            m.sram_base_addr
        ),
    );
    if let Some(mp) = &d.module_params {
        kv(
            lines,
            p,
            "Memory Protection",
            format!(
                "HBM ECC: {}  |  DRAM Scrambler: {}  |  SRAM Scrambler: {}  |  Page Scrub: {}",
                if mp.hbm_ecc { "ON" } else { "OFF" },
                if mp.dram_scrambler { "ON" } else { "OFF" },
                if mp.sram_scrambler { "ON" } else { "OFF" },
                if mp.dram_page_scrub { "ON" } else { "OFF" },
            ),
        );
    }
    kv(
        lines,
        p,
        "HBM Row Repair (RMA)",
        format!(
            "Replaced Rows: {}  |  Pending Rows: {}",
            m.hbm_replaced_rows.len(),
            m.hbm_pending_rows
                .map(|x| x.to_string())
                .unwrap_or_else(|| "N/A".into())
        ),
    );
    for (i, r) in m.hbm_replaced_rows.iter().enumerate() {
        raw_line(
            lines,
            p,
            format!(
                "  Row #{i}: HBM={} PC={} SID={} Bank={} Row=0x{:04x} Cause={}",
                r.hbm_idx, r.pc, r.sid, r.bank_idx, r.row_addr, r.cause
            ),
        );
    }
    section_footer(lines, p);

    if !d.sync_managers.is_empty() {
        section_header(lines, p, "SYNC MANAGER ALLOCATIONS (PER DCORE)");
        raw_line(
            lines,
            p,
            format!(
                "{}{:<10} {:>18} {:>18} {:>16}{}",
                p.white(),
                "DCORE",
                "FIRST USER SOB",
                "FIRST USER MON",
                "FIRST USER CQ",
                p.reset()
            ),
        );
        for sm in &d.sync_managers {
            raw_line(
                lines,
                p,
                format!(
                    "DCORE{:<5} {:>18} {:>18} {:>16}",
                    sm.dcore, sm.first_available_sob, sm.first_available_mon, sm.first_available_cq
                ),
            );
        }
        kv(
            lines,
            p,
            "User Interrupts",
            format!(
                "First IRQ: {}  |  Count: {}  |  TPC Assert IRQ: {}  |  Engine Intr Reg: 0x{:016x}",
                d.cores.first_user_interrupt,
                d.cores.num_user_interrupts,
                d.cores.tpc_interrupt_id,
                d.cores.engine_core_interrupt_reg_addr
            ),
        );
        section_footer(lines, p);
    }
}

fn render_sensors(lines: &mut Vec<String>, p: &Palette, d: &DeviceSnapshot) {
    section_header(lines, p, "POWER & ENERGY TELEMETRY");
    kv(
        lines,
        p,
        "Live Power Draw",
        format!(
            "{}  (Max Cap: {}  |  Allowed Range: {} – {})",
            d.power_cur_mw
                .map(|w| format!("{:.2} W", w as f64 / 1000.0))
                .unwrap_or_else(|| "N/A".into()),
            d.power_max_cap_mw
                .map(|w| format!("{:.0} W", w as f64 / 1000.0))
                .unwrap_or_else(|| "N/A".into()),
            d.power_limit_min_mw
                .map(|w| format!("{:.0} W", w as f64 / 1000.0))
                .unwrap_or_else(|| "-".into()),
            d.power_limit_max_mw
                .map(|w| format!("{:.0} W", w as f64 / 1000.0))
                .unwrap_or_else(|| "-".into()),
        ),
    );
    if let Some(hw) = &d.hwmon {
        for pw in &hw.powers {
            kv(
                lines,
                p,
                &format!("HWMON {} (power{})", pw.label, pw.index),
                format!(
                    "Now: {:.2} W  |  Peak Since Boot: {}",
                    pw.input_w,
                    pw.highest_w
                        .map(|h| format!("{h:.2} W"))
                        .unwrap_or_else(|| "-".into())
                ),
            );
        }
    }
    if let Some(en) = d.total_energy_mj {
        kv(
            lines,
            p,
            "Cumulative Energy",
            format!(
                "{:.2} Wh  ({:.3} MJ / {} mJ)",
                en as f64 / 3_600_000.0,
                en as f64 / 1_000_000_000.0,
                en
            ),
        );
    }
    section_footer(lines, p);

    let Some(hw) = &d.hwmon else {
        raw_line(lines, p, "No hwmon sensors found.");
        return;
    };

    section_header(
        lines,
        p,
        &format!(
            "TEMPERATURES ({} CHANNELS — {} LABELS)",
            hw.temps.len(),
            if hw.labels_verified { "HL225 VERIFIED" } else { "GENERIC" }
        ),
    );
    raw_line(
        lines,
        p,
        format!(
            "{}{:<6} {:<18} {:<14} {:>8} {:>9} {:>9} {:>8}{}",
            p.white(),
            "CH",
            "SENSOR",
            "GROUP",
            "NOW",
            "PEAK",
            "CRIT",
            "OFFSET",
            p.reset()
        ),
    );
    for t in &hw.temps {
        let t_col = if t.crit_c.is_some_and(|c| t.input_c >= c - 10.0) {
            p.red()
        } else if t.input_c >= 70.0 {
            p.yellow()
        } else {
            p.green()
        };
        raw_line(
            lines,
            p,
            format!(
                "t{:<5} {:<18} {:<14} {}{:>6.1}°C{} {:>9} {:>9} {:>8}",
                t.index,
                t.label,
                t.group,
                t_col,
                t.input_c,
                p.reset(),
                t.highest_c
                    .map(|v| format!("{v:.1}°C"))
                    .unwrap_or_else(|| "-".into()),
                t.crit_c
                    .map(|v| format!("{v:.0}°C"))
                    .unwrap_or_else(|| "-".into()),
                t.offset_c
                    .map(|v| format!("{v:+.2}°"))
                    .unwrap_or_else(|| "-".into()),
            ),
        );
    }
    section_footer(lines, p);

    section_header(
        lines,
        p,
        &format!(
            "VOLTAGE ({}) & CURRENT ({}) RAILS",
            hw.voltages.len(),
            hw.currents.len()
        ),
    );
    // Print board supply voltages first, then compact PVT summary + full grid
    for v in hw.voltages.iter().filter(|v| v.group != "On-Die PVT") {
        kv(
            lines,
            p,
            &format!("{} (in{})", v.label, v.index),
            format!(
                "{:.3} V  (peak: {})",
                v.input_v,
                v.highest_v
                    .map(|h| format!("{h:.3} V"))
                    .unwrap_or_else(|| "-".into())
            ),
        );
    }
    let pvts: Vec<_> = hw
        .voltages
        .iter()
        .filter(|v| v.group == "On-Die PVT")
        .collect();
    if !pvts.is_empty() {
        let min_v = pvts.iter().map(|v| v.input_v).reduce(f64::min).unwrap_or(0.0);
        let max_v = pvts.iter().map(|v| v.input_v).reduce(f64::max).unwrap_or(0.0);
        kv(
            lines,
            p,
            &format!("On-Die PVT ({} rails)", pvts.len()),
            format!("Range: {min_v:.3} V – {max_v:.3} V"),
        );
        for chunk in pvts.chunks(4) {
            let row = chunk
                .iter()
                .map(|v| format!("in{:02}:{:.3}V", v.index, v.input_v))
                .collect::<Vec<_>>()
                .join("   ");
            raw_line(lines, p, format!("  {row}"));
        }
    }
    for c in &hw.currents {
        kv(
            lines,
            p,
            &format!("{} (curr{})", c.label, c.index),
            format!(
                "{:.3} A  (peak: {})",
                c.input_a,
                c.highest_a
                    .map(|h| format!("{h:.3} A"))
                    .unwrap_or_else(|| "-".into())
            ),
        );
    }
    section_footer(lines, p);
}

fn render_eeprom(lines: &mut Vec<String>, p: &Palette, d: &DeviceSnapshot) {
    section_header(lines, p, "BOARD FRU / EEPROM DECODED DATA");
    let Some(ee) = &d.eeprom else {
        raw_line(lines, p, "EEPROM not readable or unrecognized layout.");
        section_footer(lines, p);
        return;
    };
    kv(
        lines,
        p,
        "EEPROM Layout Version",
        format!("v{}  ({} bytes raw)", ee.layout_version, ee.raw_len),
    );
    kv(lines, p, "Production Serial Number", &ee.production_serial);
    kv(lines, p, "PCB Part Number", &ee.pcb_part_number);
    kv(
        lines,
        p,
        "PCB Version / Assembly",
        format!("PCB: {}  |  Assembly: {}", ee.pcb_ver, ee.pcb_assembly_ver),
    );
    kv(lines, p, "Vendor System Product", &ee.vendor_system_product);
    kv(lines, p, "Board Description", &ee.board_description);
    kv(
        lines,
        p,
        "Habana Product / Rev",
        format!("HL-{}  (HL Revision {})", ee.system_product_hl, ee.hl_revision),
    );
    kv(
        lines,
        p,
        "Factory Rated Limits",
        format!(
            "Max Power: {} W  |  Max Freq: {} MHz  |  PCIe: Gen{}",
            ee.max_power_watts, ee.max_freq_mhz, ee.pcie_gen
        ),
    );
    kv(
        lines,
        p,
        "DDR Field / ADC Calib",
        format!(
            "DDR raw: 0x{:04x}  |  ADC Calib: 0x{:04x}",
            ee.ddr_type_speed_raw, ee.adc_calibration
        ),
    );
    if let Some(v) = ee.conf_data_version {
        kv(lines, p, "Conf Data Version", format!("0x{v:08x}"));
    }
    if let Some(v) = ee.pldm_package_version {
        kv(lines, p, "PLDM Package Version", format!("0x{v:08x}"));
    }
    let crc1 = if ee.section1_crc_ok {
        format!("{}PASS{} (0x{:08x})", p.green(), p.reset(), ee.section1_crc_stored)
    } else {
        format!(
            "{}FAIL{} (stored 0x{:08x} != calc 0x{:08x})",
            p.red(),
            p.reset(),
            ee.section1_crc_stored,
            ee.section1_crc_calc
        )
    };
    kv(lines, p, "Section 1 CRC-32", crc1);
    if let (Some(ok), Some(st), Some(ca)) = (
        ee.section2_crc_ok,
        ee.section2_crc_stored,
        ee.section2_crc_calc,
    ) {
        let crc2 = if ok {
            format!("{}PASS{} (0x{st:08x})", p.green(), p.reset())
        } else {
            format!("{}FAIL{} (stored 0x{st:08x} != calc 0x{ca:08x})", p.red(), p.reset())
        };
        kv(lines, p, "Section 2 CRC-32", crc2);
    }
    for m in &ee.mac_ranges {
        kv(
            lines,
            p,
            &format!("Factory MAC Block #{}", m.slot),
            format!("{}  (count: {} consecutive MACs)", m.base_mac, m.count),
        );
    }
    section_footer(lines, p);
}

fn render_firmware(lines: &mut Vec<String>, p: &Palette, d: &DeviceSnapshot) {
    let fw = &d.firmware;
    section_header(lines, p, "FIRMWARE & DRIVER VERSIONS");
    kv(lines, p, "Linux Kernel Driver", &fw.driver_ver);
    kv(lines, p, "Preboot / BTL", &fw.preboot_btl_ver);
    kv(lines, p, "U-Boot", &fw.uboot_ver);
    kv(lines, p, "ARCMGMT / CpuCP", &fw.armcp_ver);
    kv(lines, p, "Firmware OS (Zephyr)", &fw.fw_os_ver);
    kv(lines, p, "ARCMGMT Linux Kernel", &fw.armcp_kernel_ver);
    kv(
        lines,
        p,
        "CPLD Version",
        format!(
            "{}  (ver={}, ts={})",
            fw.cpld_ver_sysfs,
            fw.cpld_version_u32
                .map(|v| format!("0x{v:x}"))
                .unwrap_or_else(|| "-".into()),
            fw.cpld_timestamp
                .map(|v| format!("0x{v:08x}"))
                .unwrap_or_else(|| "-".into()),
        ),
    );
    kv(
        lines,
        p,
        "VRM / Infineon FW",
        format!(
            "{}  (1st={}, 2nd={})",
            fw.vrm_ver_sysfs,
            fw.infineon_ver
                .map(|v| format!("0x{v:x}"))
                .unwrap_or_else(|| "-".into()),
            fw.infineon_2nd_ver
                .map(|v| format!("0x{v:x}"))
                .unwrap_or_else(|| "-".into()),
        ),
    );
    if !fw.thermal_ver.is_empty() {
        kv(lines, p, "Thermal FW", &fw.thermal_ver);
    }
    section_footer(lines, p);

    let sec = &d.security;
    section_header(lines, p, "SECURITY & TPM 2.0 ATTESTATION");
    kv(
        lines,
        p,
        "Hardware Security",
        if sec.security_enabled {
            format!("{}ENABLED (Secure Boot / Root of Trust){}", p.green(), p.reset())
        } else {
            format!("{}DISABLED{}", p.yellow(), p.reset())
        },
    );
    kv(
        lines,
        p,
        "Signed Device Info",
        if sec.dev_signed_ok {
            format!(
                "{}VERIFIED PAYLOAD{} (pub={}B, cert={}B, sig={}B)",
                p.green(),
                p.reset(),
                sec.dev_signed_pub_len,
                sec.dev_signed_cert_len,
                sec.dev_signed_sig_len
            )
        } else {
            "Unavailable".into()
        },
    );
    if sec.attest_ok {
        kv(
            lines,
            p,
            "TPM 2.0 Boot Quote",
            format!(
                "{} PCRs × {}B (SHA-{}), quote={}B, pub={}B, cert={}B, sig={}B",
                sec.attest_pcr_count,
                sec.attest_pcr_len,
                sec.attest_pcr_len as u16 * 8,
                sec.attest_quote_len,
                sec.attest_pub_len,
                sec.attest_cert_len,
                sec.attest_sig_len
            ),
        );
        for (i, hex) in sec.pcrs_hex.iter().enumerate() {
            kv(lines, p, &format!("TPM PCR[{i}]"), hex);
        }
    }
    section_footer(lines, p);

    if !fw.fdt_versions.is_empty() {
        section_header(lines, p, "FIRMWARE PASSTHROUGH FDT VERSION TREE");
        for prop in &fw.fdt_versions {
            if prop.name == "compatible" || prop.name == "name" || prop.value.is_empty() {
                continue;
            }
            kv(lines, p, &format!("{}/{}", prop.path, prop.name), &prop.value);
        }
        section_footer(lines, p);
    }
}

fn render_pcie_net(lines: &mut Vec<String>, p: &Palette, d: &DeviceSnapshot) {
    let pc = &d.pcie;
    section_header(lines, p, "PCI EXPRESS LINK, BARS & AER");
    kv(
        lines,
        p,
        "Link Speed / Width",
        format!(
            "Current: {} x{}   (Max: {} x{})",
            pc.current_link_speed, pc.current_link_width, pc.max_link_speed, pc.max_link_width
        ),
    );
    kv(
        lines,
        p,
        "Power / NUMA / Affinity",
        format!(
            "State: {}  |  NUMA: {}  |  Local CPUs: {}",
            pc.power_state, pc.numa_node, pc.local_cpulist
        ),
    );
    kv(
        lines,
        p,
        "Interrupts / DMA / ARI",
        format!(
            "IRQ: {}  |  MSI-X Vectors: {}  |  DMA Mask: {}-bit  |  ARI: {}",
            pc.irq, pc.msi_irq_count, pc.dma_mask_bits, pc.ari_enabled
        ),
    );
    kv(
        lines,
        p,
        "Live PCIe Counters",
        format!(
            "RX: {} KB/s  |  TX: {} KB/s  |  Replays: {}",
            pc.rx_throughput_kbps
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".into()),
            pc.tx_throughput_kbps
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".into()),
            pc.replay_cnt
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".into()),
        ),
    );
    for bar in &pc.bars {
        kv(
            lines,
            p,
            &bar.label,
            format!(
                "0x{:012x} – 0x{:012x}  ({})",
                bar.start,
                bar.end,
                fmt_bytes(bar.size)
            ),
        );
    }
    let aer_cor: u64 = pc
        .aer_correctable
        .iter()
        .find(|(k, _)| k == "TOTAL_ERR_COR")
        .map(|(_, v)| *v)
        .unwrap_or(0);
    let aer_nf: u64 = pc
        .aer_nonfatal
        .iter()
        .find(|(k, _)| k == "TOTAL_ERR_NONFATAL")
        .map(|(_, v)| *v)
        .unwrap_or(0);
    let aer_fat: u64 = pc
        .aer_fatal
        .iter()
        .find(|(k, _)| k == "TOTAL_ERR_FATAL")
        .map(|(_, v)| *v)
        .unwrap_or(0);
    kv(
        lines,
        p,
        "PCIe AER Errors",
        format!("Correctable: {aer_cor}  |  Non-Fatal: {aer_nf}  |  Fatal: {aer_fat}"),
    );
    section_footer(lines, p);

    let net = &d.network;
    section_header(lines, p, "INFINIBAND / ROCE SCALE-UP & SCALE-OUT (24 PORTS)");
    kv(
        lines,
        p,
        "RDMA / IB Device",
        format!(
            "{}  |  Node GUID: {}  |  Sys GUID: {}",
            if net.ib_device_name.is_empty() {
                "N/A"
            } else {
                &net.ib_device_name
            },
            if net.node_guid.is_empty() { "-" } else { &net.node_guid },
            if net.sys_image_guid.is_empty() {
                "-"
            } else {
                &net.sys_image_guid
            }
        ),
    );
    kv(
        lines,
        p,
        "Port Summary",
        format!(
            "{}/{} links UP  |  Mask: {}  |  Ext Mask: {}",
            net.ports_up,
            net.ports_total,
            if net.ports_mask_hex.is_empty() {
                format!("0x{:06x}", d.cores.nic_ports_mask)
            } else {
                net.ports_mask_hex.clone()
            },
            if net.ext_ports_mask_hex.is_empty() {
                format!("0x{:06x}", d.cores.nic_ports_external_mask)
            } else {
                net.ext_ports_mask_hex.clone()
            }
        ),
    );
    for chunk in net.ports.chunks(4) {
        let row = chunk
            .iter()
            .map(|port| {
                let st = match port.link_up {
                    Some(true) => format!("{}UP  {}", p.green(), p.reset()),
                    Some(false) => format!("{}DOWN{}", p.dim(), p.reset()),
                    None => "N/A ".into(),
                };
                let role = if port.external { "E" } else { "I" };
                format!("P{:02}({role}):{st}", port.port)
            })
            .collect::<Vec<_>>()
            .join("   ");
        raw_line(lines, p, format!("  {row}"));
    }
    if let Some(first_ib) = net.ports.iter().find(|x| !x.ib_rate.is_empty()) {
        kv(
            lines,
            p,
            "IB Port Rate / Layer",
            format!("{}  ({})", first_ib.ib_rate, first_ib.ib_link_layer),
        );
    }
    section_footer(lines, p);
}

fn render_health(lines: &mut Vec<String>, p: &Palette, d: &DeviceSnapshot) {
    section_header(lines, p, "DEVICE LIFECYCLE, TIME SYNC & ERROR DIAGNOSTICS");
    kv(
        lines,
        p,
        "Reset Counters",
        format!(
            "Hard Resets: {}  |  Soft Resets: {}",
            d.hard_reset_cnt
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".into()),
            d.soft_reset_cnt
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".into()),
        ),
    );
    if let Some(os) = &d.open_stats {
        kv(
            lines,
            p,
            "Compute Open Stats",
            format!(
                "Total Opens: {}  |  Last Duration: {} ms  |  Active Ctx: {}  |  Mapped: {}",
                os.open_counter,
                os.last_open_period_ms,
                os.is_compute_ctx_active,
                os.compute_ctx_has_mapped_resources
            ),
        );
    }
    if let Some(ts) = &d.time_sync {
        kv(
            lines,
            p,
            "Time Sync",
            format!(
                "Device: {}  |  Host ns: {}  |  TSC: {}",
                ts.device_time, ts.host_time_ns, ts.tsc_time
            ),
        );
    }
    if let Some(cs) = &d.health.cs_drops {
        let total = cs.out_of_mem_total
            + cs.parsing_total
            + cs.queue_full_total
            + cs.dev_in_reset_total
            + cs.max_in_flight_total
            + cs.validation_total;
        kv(
            lines,
            p,
            "CS Drop Counters",
            format!(
                "Total: {total}  (OOM:{} Parse:{} QFull:{} Reset:{} MaxFlight:{} Valid:{})",
                cs.out_of_mem_total,
                cs.parsing_total,
                cs.queue_full_total,
                cs.dev_in_reset_total,
                cs.max_in_flight_total,
                cs.validation_total
            ),
        );
    }
    kv(
        lines,
        p,
        "Last Captured Errors",
        format!(
            "RAZWI: {} | PageFault: {} | Timeout: {} | UndefOp: {}",
            d.health.last_razwi.as_deref().unwrap_or("None"),
            d.health.last_page_fault.as_deref().unwrap_or("None"),
            d.health
                .last_cs_timeout
                .map(|(t, s)| format!("ts={t} seq={s}"))
                .unwrap_or_else(|| "None".into()),
            d.health.last_undef_opcode.as_deref().unwrap_or("None"),
        ),
    );
    if d.health.nonzero_hw_events.is_empty() {
        kv(lines, p, "Aggregate HW Events", "0 non-zero hardware events");
    } else {
        let summary = d
            .health
            .nonzero_hw_events
            .iter()
            .take(12)
            .map(|(id, cnt)| format!("ev#{id}={cnt}"))
            .collect::<Vec<_>>()
            .join(", ");
        kv(
            lines,
            p,
            &format!("Aggregate HW Events ({})", d.health.nonzero_hw_events.len()),
            summary,
        );
    }
    section_footer(lines, p);

    if let Some(mp) = &d.module_params {
        section_header(lines, p, "KERNEL DRIVER MODULE PARAMETERS");
        kv(
            lines,
            p,
            "DRM Accel / MMU / HugePg",
            format!(
                "DRM_ACCEL: {}  |  MMU: {}  |  HugePage Opt: {}  |  Cache: {}",
                d.drm_accel_enabled
                    .map(|b| if b { "ON" } else { "OFF" })
                    .unwrap_or("-"),
                if mp.mmu_enable { "ON" } else { "OFF" },
                if mp.huge_page_opt { "ON" } else { "OFF" },
                if mp.cache_enabled { "ON" } else { "OFF" },
            ),
        );
        kv(
            lines,
            p,
            "Reliability / Watchdog",
            format!(
                "Heartbeat: {}  |  Reset-on-Lockup: {}  |  Hard-Reset-on-FW-Err: {}  |  Timeout: {}s",
                if mp.heartbeat { "ON" } else { "OFF" },
                if mp.reset_on_lockup { "ON" } else { "OFF" },
                if mp.hard_reset_on_fw_events { "ON" } else { "OFF" },
                mp.timeout_locked_sec
            ),
        );
        kv(
            lines,
            p,
            "Masks / Power / FW",
            format!(
                "Clock Gating: {}  |  NIC Lanes/Port: {}  |  FW Components: 0x{:x}  |  AXI Drain: {}",
                if mp.clock_gating { "ON" } else { "OFF" },
                mp.nic_lanes_per_port,
                mp.fw_loading,
                mp.axi_drain
            ),
        );
        section_footer(lines, p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_mark_is_fixed_width_and_only_in_terminal_reports() {
        let host = HostSnapshot {
            hostname: "test".into(),
            kernel_release: "6.8".into(),
            timestamp_utc: "now".into(),
            devices: vec![],
        };
        let plain = render_full_report(&host, None, false, true);
        let color = render_full_report(&host, None, true, true);
        let piped = render_full_report(&host, None, false, false);
        for (mark, line) in ASCII_LOGO.into_iter().zip(plain.lines()) {
            assert!(mark.is_ascii() && mark.len() == ASCII_LOGO[0].len());
            assert!(line.starts_with(mark));
            assert!(color.contains(mark));
            assert!(!piped.contains(mark));
        }
        assert!(!plain.contains('\x1b'));
        assert_eq!(
            piped.lines().nth(1),
            Some(" GAUDI2-Z  Host: test  Kernel: 6.8  Units: 0  [now]")
        );
    }
}
