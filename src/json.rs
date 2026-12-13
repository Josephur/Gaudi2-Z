//! Zero-dependency complete deterministic JSON serializer for `HostSnapshot`.
//! Powers both `--json` CLI output, `--html` offline snapshots, and `--web` `/api/snapshot`.

use crate::model::*;

struct JsonBuf {
    s: String,
    indent: usize,
}

impl JsonBuf {
    fn new() -> Self {
        Self {
            s: String::with_capacity(32_768),
            indent: 0,
        }
    }

    fn nl(&mut self) {
        self.s.push('\n');
        for _ in 0..self.indent {
            self.s.push_str("  ");
        }
    }

    fn push_str_lit(&mut self, val: &str) {
        self.s.push('"');
        for ch in val.chars() {
            match ch {
                '"' => self.s.push_str("\\\""),
                '\\' => self.s.push_str("\\\\"),
                '\n' => self.s.push_str("\\n"),
                '\r' => self.s.push_str("\\r"),
                '\t' => self.s.push_str("\\t"),
                '<' => self.s.push_str("\\u003c"),
                '>' => self.s.push_str("\\u003e"),
                c if (c as u32) < 0x20 => self.s.push_str(&format!("\\u{:04x}", c as u32)),
                c => self.s.push(c),
            }
        }
        self.s.push('"');
    }

    fn obj_start(&mut self) {
        self.s.push('{');
        self.indent += 1;
    }

    fn obj_end(&mut self) {
        self.indent -= 1;
        self.nl();
        self.s.push('}');
    }

    fn arr_start(&mut self) {
        self.s.push('[');
        self.indent += 1;
    }

    fn arr_end(&mut self) {
        self.indent -= 1;
        self.nl();
        self.s.push(']');
    }

    fn key(&mut self, first: &mut bool, k: &str) {
        if !*first {
            self.s.push(',');
        }
        *first = false;
        self.nl();
        self.push_str_lit(k);
        self.s.push_str(": ");
    }

    fn kv_str(&mut self, first: &mut bool, k: &str, v: &str) {
        self.key(first, k);
        self.push_str_lit(v);
    }

    fn kv_opt_str(&mut self, first: &mut bool, k: &str, v: Option<&str>) {
        self.key(first, k);
        match v {
            Some(s) => self.push_str_lit(s),
            None => self.s.push_str("null"),
        }
    }

    fn kv_u64(&mut self, first: &mut bool, k: &str, v: u64) {
        self.key(first, k);
        self.s.push_str(&v.to_string());
    }

    fn kv_opt_u64(&mut self, first: &mut bool, k: &str, v: Option<u64>) {
        self.key(first, k);
        match v {
            Some(n) => self.s.push_str(&n.to_string()),
            None => self.s.push_str("null"),
        }
    }

    fn kv_opt_i64(&mut self, first: &mut bool, k: &str, v: Option<i64>) {
        self.key(first, k);
        match v {
            Some(n) => self.s.push_str(&n.to_string()),
            None => self.s.push_str("null"),
        }
    }

    fn kv_f64(&mut self, first: &mut bool, k: &str, v: f64) {
        self.key(first, k);
        if v.is_finite() {
            self.s.push_str(&format!("{v:.3}"));
        } else {
            self.s.push_str("null");
        }
    }

    fn kv_opt_f64(&mut self, first: &mut bool, k: &str, v: Option<f64>) {
        self.key(first, k);
        match v {
            Some(n) if n.is_finite() => self.s.push_str(&format!("{n:.3}")),
            _ => self.s.push_str("null"),
        }
    }

    fn kv_bool(&mut self, first: &mut bool, k: &str, v: bool) {
        self.key(first, k);
        self.s.push_str(if v { "true" } else { "false" });
    }

    fn kv_opt_bool(&mut self, first: &mut bool, k: &str, v: Option<bool>) {
        self.key(first, k);
        match v {
            Some(b) => self.s.push_str(if b { "true" } else { "false" }),
            None => self.s.push_str("null"),
        }
    }
}

fn write_unit_list(j: &mut JsonBuf, units: &[PhysicalUnitStatus]) {
    j.arr_start();
    for (i, u) in units.iter().enumerate() {
        if i > 0 {
            j.s.push(',');
        }
        j.nl();
        j.obj_start();
        let mut f = true;
        j.kv_u64(&mut f, "bit", u.bit as u64);
        j.kv_str(&mut f, "name", &u.name);
        j.kv_str(&mut f, "dcore", &u.dcore);
        j.kv_bool(&mut f, "is_spare", u.is_spare);
        j.kv_str(&mut f, "state", u.state.as_str());
        j.obj_end();
    }
    j.arr_end();
}

fn write_aer_list(j: &mut JsonBuf, items: &[(String, u64)]) {
    j.obj_start();
    let mut f = true;
    for (k, v) in items {
        j.kv_u64(&mut f, k, *v);
    }
    j.obj_end();
}

pub fn serialize_host_snapshot(host: &HostSnapshot) -> String {
    let mut j = JsonBuf::new();
    j.obj_start();
    let mut f = true;
    j.kv_str(&mut f, "tool", "gaudi2-z");
    j.kv_str(&mut f, "version", env!("CARGO_PKG_VERSION"));
    j.kv_str(&mut f, "hostname", &host.hostname);
    j.kv_str(&mut f, "kernel_release", &host.kernel_release);
    j.kv_str(&mut f, "timestamp_utc", &host.timestamp_utc);
    j.kv_u64(&mut f, "device_count", host.devices.len() as u64);

    j.key(&mut f, "devices");
    j.arr_start();
    for (idx, d) in host.devices.iter().enumerate() {
        if idx > 0 {
            j.s.push(',');
        }
        j.nl();
        write_device(&mut j, d);
    }
    j.arr_end();

    j.obj_end();
    j.s.push('\n');
    j.s
}

fn write_device(j: &mut JsonBuf, d: &DeviceSnapshot) {
    j.obj_start();
    let mut f = true;
    j.kv_u64(&mut f, "index", d.index as u64);
    j.kv_str(&mut f, "accel_name", &d.accel_name);
    j.kv_str(&mut f, "control_dev_path", &d.control_dev_path);
    j.kv_str(&mut f, "sysfs_path", &d.sysfs_path);
    j.kv_opt_str(
        &mut f,
        "control_access_error",
        d.control_access_error.as_deref(),
    );
    j.kv_str(&mut f, "pci_bdf", &d.pci_bdf);
    j.kv_str(&mut f, "vendor_id", &format!("0x{:04x}", d.vendor_id));
    j.kv_str(&mut f, "device_id", &format!("0x{:04x}", d.device_id));
    j.kv_str(
        &mut f,
        "subsys_vendor_id",
        &format!("0x{:04x}", d.subsys_vendor_id),
    );
    j.kv_str(
        &mut f,
        "subsys_device_id",
        &format!("0x{:04x}", d.subsys_device_id),
    );
    j.kv_str(&mut f, "device_model", pci_device_display_name(d.device_id));
    j.kv_str(&mut f, "device_type_sysfs", &d.device_type_sysfs);
    j.kv_str(&mut f, "revision_id", &format!("0x{:02x}", d.revision_id));
    j.kv_str(&mut f, "card_name", &d.card_name);
    j.kv_opt_str(&mut f, "card_type", d.card_type.map(card_type_name));
    j.kv_opt_u64(&mut f, "card_location", d.card_location.map(u64::from));
    j.kv_opt_u64(&mut f, "module_id", d.module_id.map(u64::from));
    j.kv_opt_u64(&mut f, "server_type_id", d.server_type.map(u64::from));
    j.kv_opt_str(&mut f, "server_type", d.server_type.map(server_type_name));
    j.kv_str(&mut f, "fuse_version", &d.fuse_version);
    j.kv_opt_u64(
        &mut f,
        "interposer_version",
        d.interposer_version.map(u64::from),
    );
    j.kv_opt_u64(
        &mut f,
        "substrate_version",
        d.substrate_version.map(u64::from),
    );
    j.kv_opt_bool(&mut f, "mme_master_slave_mode", d.mme_master_slave_mode);
    j.kv_opt_bool(&mut f, "odp_supported", d.odp_supported);
    j.kv_opt_bool(&mut f, "drm_accel_enabled", d.drm_accel_enabled);
    j.kv_opt_bool(
        &mut f,
        "eq_health_check_supported",
        d.eq_health_check_supported,
    );
    j.kv_str(
        &mut f,
        "status",
        d.status_code
            .map(device_status_name)
            .unwrap_or(d.status_sysfs.as_str()),
    );
    j.kv_opt_u64(&mut f, "soft_reset_stall", d.soft_reset_stall.map(u64::from));
    j.kv_opt_bool(&mut f, "is_idle", d.is_idle);

    j.key(&mut f, "busy_engines");
    j.arr_start();
    for (i, eng) in d.busy_engines.iter().enumerate() {
        if i > 0 {
            j.s.push(',');
        }
        j.nl();
        j.push_str_lit(eng);
    }
    j.arr_end();

    j.kv_opt_u64(&mut f, "utilization_pct", d.utilization_pct.map(u64::from));
    j.kv_opt_u64(&mut f, "hard_reset_cnt", d.hard_reset_cnt.map(u64::from));
    j.kv_opt_u64(&mut f, "soft_reset_cnt", d.soft_reset_cnt.map(u64::from));
    j.kv_opt_u64(&mut f, "clk_cur_mhz", d.clk_cur_mhz.map(u64::from));
    j.kv_opt_u64(&mut f, "clk_max_mhz", d.clk_max_mhz.map(u64::from));
    j.kv_opt_str(&mut f, "pll_map_hex", d.pll_map_hex.as_deref());
    j.kv_opt_u64(&mut f, "power_cur_mw", d.power_cur_mw);
    j.kv_opt_u64(&mut f, "power_max_cap_mw", d.power_max_cap_mw);
    j.kv_opt_u64(
        &mut f,
        "power_limit_min_mw",
        d.power_limit_min_mw.map(u64::from),
    );
    j.kv_opt_u64(
        &mut f,
        "power_limit_max_mw",
        d.power_limit_max_mw.map(u64::from),
    );
    j.kv_opt_u64(&mut f, "total_energy_mj", d.total_energy_mj);
    j.kv_opt_u64(&mut f, "current_p_state", d.current_p_state.map(u64::from));

    let mut ps_sorted = d.supported_p_states.clone();
    ps_sorted.sort();
    j.key(&mut f, "supported_p_states");
    j.s.push('[');
    for (i, ps) in ps_sorted.iter().enumerate() {
        if i > 0 {
            j.s.push_str(", ");
        }
        j.s.push_str(&ps.to_string());
    }
    j.s.push(']');

    j.key(&mut f, "psoc_pci_pll");
    if let Some(pp) = &d.psoc_pci_pll {
        j.obj_start();
        let mut pf = true;
        j.kv_u64(&mut pf, "nr", pp.nr as u64);
        j.kv_u64(&mut pf, "nf", pp.nf as u64);
        j.kv_u64(&mut pf, "od", pp.od as u64);
        j.kv_u64(&mut pf, "div_factor", pp.div_factor as u64);
        j.obj_end();
    } else {
        j.s.push_str("null");
    }

    j.key(&mut f, "throttle");
    if let Some(th) = &d.throttle {
        j.obj_start();
        let mut tf = true;
        j.kv_u64(&mut tf, "reason_mask", th.reason_mask as u64);
        j.kv_bool(&mut tf, "power_active", th.power_active);
        j.kv_bool(&mut tf, "thermal_active", th.thermal_active);
        j.kv_u64(&mut tf, "power_timestamp_us", th.power_timestamp_us);
        j.kv_u64(&mut tf, "thermal_timestamp_us", th.thermal_timestamp_us);
        j.kv_u64(&mut tf, "power_duration_ns", th.power_duration_ns);
        j.kv_u64(&mut tf, "thermal_duration_ns", th.thermal_duration_ns);
        j.obj_end();
    } else {
        j.s.push_str("null");
    }

    j.key(&mut f, "open_stats");
    if let Some(os) = &d.open_stats {
        j.obj_start();
        let mut of = true;
        j.kv_u64(&mut of, "open_counter", os.open_counter);
        j.kv_u64(&mut of, "last_open_period_ms", os.last_open_period_ms);
        j.kv_bool(&mut of, "is_compute_ctx_active", os.is_compute_ctx_active);
        j.kv_bool(&mut of, "compute_ctx_in_release", os.compute_ctx_in_release);
        j.kv_bool(
            &mut of,
            "compute_ctx_has_mapped_resources",
            os.compute_ctx_has_mapped_resources,
        );
        j.obj_end();
    } else {
        j.s.push_str("null");
    }

    j.key(&mut f, "time_sync");
    if let Some(ts) = &d.time_sync {
        j.obj_start();
        let mut tf = true;
        j.kv_u64(&mut tf, "device_time", ts.device_time);
        j.kv_u64(&mut tf, "host_time_ns", ts.host_time_ns);
        j.kv_u64(&mut tf, "tsc_time", ts.tsc_time);
        j.obj_end();
    } else {
        j.s.push_str("null");
    }

    // Cores summary
    j.key(&mut f, "cores");
    j.obj_start();
    {
        let mut cf = true;
        j.kv_str(
            &mut cf,
            "tpc_enabled_mask",
            &format!("0x{:016x}", d.cores.tpc_enabled_mask),
        );
        j.kv_u64(
            &mut cf,
            "tpc_enabled_count",
            d.cores.tpc_enabled_mask.count_ones() as u64,
        );
        j.kv_str(
            &mut cf,
            "mme_enabled_mask",
            &format!("0x{:08x}", d.cores.mme_enabled_mask),
        );
        j.kv_u64(
            &mut cf,
            "mme_enabled_count",
            d.cores.mme_enabled_mask.count_ones() as u64,
        );
        j.kv_str(
            &mut cf,
            "edma_enabled_mask",
            &format!("0x{:08x}", d.cores.edma_enabled_mask),
        );
        j.kv_u64(
            &mut cf,
            "edma_enabled_count",
            d.cores.edma_enabled_mask.count_ones() as u64,
        );
        j.kv_str(
            &mut cf,
            "decoder_enabled_mask",
            &format!("0x{:08x}", d.cores.decoder_enabled_mask),
        );
        j.kv_u64(
            &mut cf,
            "decoder_enabled_count",
            d.cores.decoder_enabled_mask.count_ones() as u64,
        );
        j.kv_str(
            &mut cf,
            "rotator_enabled_mask",
            &format!("0x{:08x}", d.cores.rotator_enabled_mask),
        );
        j.kv_u64(
            &mut cf,
            "rotator_enabled_count",
            d.cores.rotator_enabled_mask.count_ones() as u64,
        );
        j.kv_str(
            &mut cf,
            "pdma_user_ch_mask",
            &format!("0x{:016x}", d.cores.pdma_user_ch_mask),
        );
        j.kv_str(
            &mut cf,
            "sched_arc_enabled_mask",
            &format!("0x{:08x}", d.cores.sched_arc_enabled_mask),
        );
        j.kv_u64(
            &mut cf,
            "sched_arc_enabled_count",
            d.cores.sched_arc_enabled_mask.count_ones() as u64,
        );
        j.kv_str(
            &mut cf,
            "nic_ports_mask",
            &format!("0x{:016x}", d.cores.nic_ports_mask),
        );
        j.kv_str(
            &mut cf,
            "nic_ports_external_mask",
            &format!("0x{:016x}", d.cores.nic_ports_external_mask),
        );
        j.kv_u64(
            &mut cf,
            "first_user_interrupt",
            d.cores.first_user_interrupt as u64,
        );
        j.kv_u64(
            &mut cf,
            "num_user_interrupts",
            d.cores.num_user_interrupts as u64,
        );
        j.kv_u64(&mut cf, "tpc_interrupt_id", d.cores.tpc_interrupt_id as u64);
        j.kv_u64(&mut cf, "num_of_events", d.cores.num_of_events as u64);
        j.kv_str(
            &mut cf,
            "engine_core_interrupt_reg_addr",
            &format!("0x{:016x}", d.cores.engine_core_interrupt_reg_addr),
        );
    }
    j.obj_end();

    // Binning (complete physical unit grids + summaries + raw masks)
    j.key(&mut f, "binning");
    j.obj_start();
    {
        let b = &d.binning;
        let mut bf = true;
        j.kv_bool(&mut bf, "raw_from_cpucp", b.raw_from_cpucp);
        j.kv_bool(
            &mut bf,
            "any_primary_core_binned",
            b.any_primary_core_binned,
        );
        j.kv_str(&mut bf, "verdict", &b.verdict);
        j.kv_opt_str(
            &mut bf,
            "tpc_binning_mask",
            b.tpc_binning_mask
                .map(|m| format!("0x{m:016x}"))
                .as_deref(),
        );
        j.kv_opt_str(
            &mut bf,
            "decoder_binning_mask",
            b.decoder_binning_mask
                .map(|m| format!("0x{m:016x}"))
                .as_deref(),
        );
        j.kv_opt_str(
            &mut bf,
            "mme_binning_mask",
            b.mme_binning_mask
                .map(|m| format!("0x{m:016x}"))
                .as_deref(),
        );
        j.kv_opt_str(
            &mut bf,
            "rot_binning_mask",
            b.rot_binning_mask
                .map(|m| format!("0x{m:08x}"))
                .as_deref(),
        );
        j.kv_opt_str(
            &mut bf,
            "edma_binning_mask",
            b.edma_binning_mask
                .map(|m| format!("0x{m:02x}"))
                .as_deref(),
        );
        j.kv_opt_str(
            &mut bf,
            "dram_binning_mask",
            b.dram_binning_mask
                .map(|m| format!("0x{m:02x}"))
                .as_deref(),
        );
        j.kv_opt_str(
            &mut bf,
            "xbar_binning_mask",
            b.xbar_binning_mask
                .map(|m| format!("0x{m:02x}"))
                .as_deref(),
        );
        j.kv_opt_u64(&mut bf, "sram_binning", b.sram_binning.map(u64::from));
        j.kv_opt_u64(
            &mut bf,
            "memory_repair_flag",
            b.memory_repair_flag.map(u64::from),
        );
        j.kv_str(&mut bf, "tpc_summary", &b.tpc_summary);
        j.kv_str(&mut bf, "vdec_summary", &b.vdec_summary);
        j.kv_str(&mut bf, "mme_summary", &b.mme_summary);
        j.kv_str(&mut bf, "edma_summary", &b.edma_summary);
        j.kv_str(&mut bf, "hbm_summary", &b.hbm_summary);
        j.kv_str(&mut bf, "xbar_summary", &b.xbar_summary);
        j.kv_str(&mut bf, "sram_summary", &b.sram_summary);
        j.kv_str(&mut bf, "rot_summary", &b.rot_summary);
        j.key(&mut bf, "tpcs");
        write_unit_list(j, &b.tpcs);
        j.key(&mut bf, "vdecs");
        write_unit_list(j, &b.vdecs);
        j.key(&mut bf, "mmes");
        write_unit_list(j, &b.mmes);
        j.key(&mut bf, "edmas");
        write_unit_list(j, &b.edmas);
        j.key(&mut bf, "hbms");
        write_unit_list(j, &b.hbms);
        j.key(&mut bf, "xbars");
        write_unit_list(j, &b.xbars);
        j.key(&mut bf, "rotators");
        write_unit_list(j, &b.rotators);
    }
    j.obj_end();

    // PLLs
    j.key(&mut f, "plls");
    j.arr_start();
    for (i, p) in d.plls.iter().enumerate() {
        if i > 0 {
            j.s.push(',');
        }
        j.nl();
        j.obj_start();
        let mut pf = true;
        j.kv_u64(&mut pf, "index", p.index as u64);
        j.kv_str(&mut pf, "name", &p.name);
        j.key(&mut pf, "outputs_mhz");
        j.s.push_str(&format!(
            "[{}, {}, {}, {}]",
            p.outputs_mhz[0], p.outputs_mhz[1], p.outputs_mhz[2], p.outputs_mhz[3]
        ));
        j.obj_end();
    }
    j.arr_end();

    // Memory & Sync Managers
    j.key(&mut f, "memory");
    j.obj_start();
    {
        let m = &d.memory;
        let mut mf = true;
        j.kv_bool(&mut mf, "dram_enabled", m.dram_enabled);
        j.kv_u64(&mut mf, "dram_total_bytes", m.dram_total_bytes);
        j.kv_u64(&mut mf, "dram_user_bytes", m.dram_user_bytes);
        j.kv_u64(&mut mf, "dram_reserved_bytes", m.dram_reserved_bytes);
        j.kv_opt_u64(&mut mf, "dram_free_bytes", m.dram_free_bytes);
        j.kv_opt_u64(&mut mf, "dram_ctx_used_bytes", m.dram_ctx_used_bytes);
        j.kv_u64(&mut mf, "dram_page_size_bytes", m.dram_page_size_bytes);
        j.kv_u64(
            &mut mf,
            "dram_default_alloc_page_bytes",
            m.dram_default_alloc_page_bytes,
        );
        j.kv_str(
            &mut mf,
            "dram_base_addr",
            &format!("0x{:016x}", m.dram_base_addr),
        );
        j.kv_opt_str(
            &mut mf,
            "alloc_page_order_mask",
            m.alloc_page_order_mask.map(|x| format!("0x{x:x}")).as_deref(),
        );
        j.kv_u64(&mut mf, "sram_size_bytes", m.sram_size_bytes as u64);
        j.kv_str(
            &mut mf,
            "sram_base_addr",
            &format!("0x{:016x}", m.sram_base_addr),
        );
        j.kv_opt_u64(
            &mut mf,
            "hbm_pending_rows",
            m.hbm_pending_rows.map(u64::from),
        );
        j.key(&mut mf, "hbm_replaced_rows");
        j.arr_start();
        for (i, r) in m.hbm_replaced_rows.iter().enumerate() {
            if i > 0 {
                j.s.push(',');
            }
            j.nl();
            j.obj_start();
            let mut rf = true;
            j.kv_u64(&mut rf, "hbm_idx", r.hbm_idx as u64);
            j.kv_u64(&mut rf, "pc", r.pc as u64);
            j.kv_u64(&mut rf, "sid", r.sid as u64);
            j.kv_u64(&mut rf, "bank_idx", r.bank_idx as u64);
            j.kv_u64(&mut rf, "row_addr", r.row_addr as u64);
            j.kv_str(&mut rf, "cause", &r.cause);
            j.obj_end();
        }
        j.arr_end();
    }
    j.obj_end();

    j.key(&mut f, "sync_managers");
    j.arr_start();
    for (i, sm) in d.sync_managers.iter().enumerate() {
        if i > 0 {
            j.s.push(',');
        }
        j.nl();
        j.obj_start();
        let mut sf = true;
        j.kv_u64(&mut sf, "dcore", sm.dcore as u64);
        j.kv_u64(&mut sf, "first_available_sob", sm.first_available_sob as u64);
        j.kv_u64(&mut sf, "first_available_mon", sm.first_available_mon as u64);
        j.kv_u64(&mut sf, "first_available_cq", sm.first_available_cq as u64);
        j.obj_end();
    }
    j.arr_end();

    // Sensors
    j.key(&mut f, "sensors");
    if let Some(hw) = &d.hwmon {
        j.obj_start();
        let mut sf = true;
        j.kv_str(&mut sf, "hwmon_name", &hw.hwmon_name);
        j.kv_str(&mut sf, "hwmon_path", &hw.hwmon_path);
        j.kv_bool(&mut sf, "labels_verified", hw.labels_verified);
        j.kv_opt_u64(
            &mut sf,
            "cpucp_active_sensor_count",
            d.cpucp_active_sensor_count.map(|n| n as u64),
        );

        j.key(&mut sf, "temperatures");
        j.arr_start();
        for (i, t) in hw.temps.iter().enumerate() {
            if i > 0 {
                j.s.push(',');
            }
            j.nl();
            j.obj_start();
            let mut tf = true;
            j.kv_u64(&mut tf, "index", t.index as u64);
            j.kv_str(&mut tf, "label", &t.label);
            j.kv_str(&mut tf, "group", &t.group);
            j.kv_f64(&mut tf, "input_c", t.input_c);
            j.kv_opt_f64(&mut tf, "highest_c", t.highest_c);
            j.kv_opt_f64(&mut tf, "crit_c", t.crit_c);
            j.kv_opt_f64(&mut tf, "offset_c", t.offset_c);
            j.obj_end();
        }
        j.arr_end();

        j.key(&mut sf, "voltages");
        j.arr_start();
        for (i, v) in hw.voltages.iter().enumerate() {
            if i > 0 {
                j.s.push(',');
            }
            j.nl();
            j.obj_start();
            let mut vf = true;
            j.kv_u64(&mut vf, "index", v.index as u64);
            j.kv_str(&mut vf, "label", &v.label);
            j.kv_str(&mut vf, "group", &v.group);
            j.kv_f64(&mut vf, "input_v", v.input_v);
            j.kv_opt_f64(&mut vf, "highest_v", v.highest_v);
            j.obj_end();
        }
        j.arr_end();

        j.key(&mut sf, "currents");
        j.arr_start();
        for (i, c) in hw.currents.iter().enumerate() {
            if i > 0 {
                j.s.push(',');
            }
            j.nl();
            j.obj_start();
            let mut cf = true;
            j.kv_u64(&mut cf, "index", c.index as u64);
            j.kv_str(&mut cf, "label", &c.label);
            j.kv_f64(&mut cf, "input_a", c.input_a);
            j.kv_opt_f64(&mut cf, "highest_a", c.highest_a);
            j.obj_end();
        }
        j.arr_end();

        j.key(&mut sf, "powers");
        j.arr_start();
        for (i, p) in hw.powers.iter().enumerate() {
            if i > 0 {
                j.s.push(',');
            }
            j.nl();
            j.obj_start();
            let mut pf = true;
            j.kv_u64(&mut pf, "index", p.index as u64);
            j.kv_str(&mut pf, "label", &p.label);
            j.kv_f64(&mut pf, "input_w", p.input_w);
            j.kv_opt_f64(&mut pf, "highest_w", p.highest_w);
            j.obj_end();
        }
        j.arr_end();
        j.obj_end();
    } else {
        j.s.push_str("null");
    }

    // EEPROM
    j.key(&mut f, "eeprom");
    if let Some(ee) = &d.eeprom {
        j.obj_start();
        let mut ef = true;
        j.kv_u64(&mut ef, "raw_len", ee.raw_len as u64);
        j.kv_u64(&mut ef, "layout_version", ee.layout_version as u64);
        j.kv_str(
            &mut ef,
            "ddr_type_speed_raw",
            &format!("0x{:04x}", ee.ddr_type_speed_raw),
        );
        j.kv_u64(&mut ef, "pcie_gen", ee.pcie_gen as u64);
        j.kv_u64(&mut ef, "max_freq_mhz", ee.max_freq_mhz as u64);
        j.kv_str(&mut ef, "production_serial", &ee.production_serial);
        j.kv_str(&mut ef, "pcb_assembly_ver", &ee.pcb_assembly_ver);
        j.kv_str(&mut ef, "pcb_ver", &ee.pcb_ver);
        j.kv_str(&mut ef, "vendor_system_product", &ee.vendor_system_product);
        j.kv_str(&mut ef, "board_description", &ee.board_description);
        j.kv_str(&mut ef, "pcb_part_number", &ee.pcb_part_number);
        j.kv_str(
            &mut ef,
            "adc_calibration",
            &format!("0x{:04x}", ee.adc_calibration),
        );
        j.kv_u64(&mut ef, "hl_revision", ee.hl_revision as u64);
        j.kv_u64(&mut ef, "max_power_watts", ee.max_power_watts as u64);
        j.kv_u64(&mut ef, "system_product_hl", ee.system_product_hl as u64);
        j.kv_opt_str(
            &mut ef,
            "conf_data_version",
            ee.conf_data_version.map(|v| format!("0x{v:08x}")).as_deref(),
        );
        j.kv_opt_str(
            &mut ef,
            "pldm_package_version",
            ee.pldm_package_version
                .map(|v| format!("0x{v:08x}"))
                .as_deref(),
        );
        j.kv_str(
            &mut ef,
            "section1_crc_stored",
            &format!("0x{:08x}", ee.section1_crc_stored),
        );
        j.kv_str(
            &mut ef,
            "section1_crc_calc",
            &format!("0x{:08x}", ee.section1_crc_calc),
        );
        j.kv_bool(&mut ef, "section1_crc_ok", ee.section1_crc_ok);
        j.kv_opt_str(
            &mut ef,
            "section2_crc_stored",
            ee.section2_crc_stored
                .map(|v| format!("0x{v:08x}"))
                .as_deref(),
        );
        j.kv_opt_str(
            &mut ef,
            "section2_crc_calc",
            ee.section2_crc_calc.map(|v| format!("0x{v:08x}")).as_deref(),
        );
        j.kv_opt_bool(&mut ef, "section2_crc_ok", ee.section2_crc_ok);
        j.key(&mut ef, "mac_ranges");
        j.arr_start();
        for (i, m) in ee.mac_ranges.iter().enumerate() {
            if i > 0 {
                j.s.push(',');
            }
            j.nl();
            j.obj_start();
            let mut mf = true;
            j.kv_u64(&mut mf, "slot", m.slot as u64);
            j.kv_str(&mut mf, "base_mac", &m.base_mac);
            j.kv_u64(&mut mf, "count", m.count as u64);
            j.obj_end();
        }
        j.arr_end();
        j.obj_end();
    } else {
        j.s.push_str("null");
    }

    // Firmware & FDT tree
    j.key(&mut f, "firmware");
    j.obj_start();
    {
        let fw = &d.firmware;
        let mut ff = true;
        j.kv_str(&mut ff, "driver_ver", &fw.driver_ver);
        j.kv_str(&mut ff, "preboot_btl_ver", &fw.preboot_btl_ver);
        j.kv_str(&mut ff, "uboot_ver", &fw.uboot_ver);
        j.kv_str(&mut ff, "armcp_ver", &fw.armcp_ver);
        j.kv_str(&mut ff, "armcp_kernel_ver", &fw.armcp_kernel_ver);
        j.kv_str(&mut ff, "fw_os_ver", &fw.fw_os_ver);
        j.kv_str(&mut ff, "cpld_ver", &fw.cpld_ver_sysfs);
        j.kv_opt_str(
            &mut ff,
            "cpld_version_u32",
            fw.cpld_version_u32.map(|v| format!("0x{v:x}")).as_deref(),
        );
        j.kv_opt_str(
            &mut ff,
            "cpld_timestamp",
            fw.cpld_timestamp.map(|v| format!("0x{v:08x}")).as_deref(),
        );
        j.kv_str(&mut ff, "vrm_ver", &fw.vrm_ver_sysfs);
        j.kv_opt_str(
            &mut ff,
            "infineon_ver",
            fw.infineon_ver.map(|v| format!("0x{v:x}")).as_deref(),
        );
        j.kv_opt_str(
            &mut ff,
            "infineon_2nd_ver",
            fw.infineon_2nd_ver.map(|v| format!("0x{v:x}")).as_deref(),
        );
        j.kv_str(&mut ff, "thermal_ver", &fw.thermal_ver);
        j.key(&mut ff, "fdt_versions");
        j.arr_start();
        let filtered: Vec<_> = fw
            .fdt_versions
            .iter()
            .filter(|p| p.name != "compatible" && p.name != "name" && !p.value.is_empty())
            .collect();
        for (i, prop) in filtered.iter().enumerate() {
            if i > 0 {
                j.s.push(',');
            }
            j.nl();
            j.obj_start();
            let mut pf = true;
            j.kv_str(&mut pf, "path", &prop.path);
            j.kv_str(&mut pf, "name", &prop.name);
            j.kv_str(&mut pf, "value", &prop.value);
            j.obj_end();
        }
        j.arr_end();
    }
    j.obj_end();

    // Security & TPM 2.0 Attestation
    j.key(&mut f, "security");
    j.obj_start();
    {
        let sec = &d.security;
        let mut sf = true;
        j.kv_bool(&mut sf, "security_enabled", sec.security_enabled);
        j.kv_opt_u64(&mut sf, "cpucp_sec_cfg", sec.cpucp_sec_cfg.map(u64::from));
        j.kv_opt_u64(&mut sf, "cpucp_keys_num", sec.cpucp_keys_num.map(u64::from));
        j.kv_opt_u64(
            &mut sf,
            "cpucp_revoked_keys",
            sec.cpucp_revoked_keys.map(u64::from),
        );
        j.kv_opt_u64(&mut sf, "cpucp_min_svn", sec.cpucp_min_svn.map(u64::from));
        j.kv_bool(&mut sf, "dev_signed_ok", sec.dev_signed_ok);
        j.kv_u64(&mut sf, "dev_signed_pub_len", sec.dev_signed_pub_len as u64);
        j.kv_u64(
            &mut sf,
            "dev_signed_cert_len",
            sec.dev_signed_cert_len as u64,
        );
        j.kv_u64(&mut sf, "dev_signed_sig_len", sec.dev_signed_sig_len as u64);
        j.kv_bool(&mut sf, "attest_ok", sec.attest_ok);
        j.kv_u64(&mut sf, "attest_pcr_count", sec.attest_pcr_count as u64);
        j.kv_u64(&mut sf, "attest_pcr_len", sec.attest_pcr_len as u64);
        j.kv_u64(&mut sf, "attest_quote_len", sec.attest_quote_len as u64);
        j.kv_u64(&mut sf, "attest_pub_len", sec.attest_pub_len as u64);
        j.kv_u64(&mut sf, "attest_cert_len", sec.attest_cert_len as u64);
        j.kv_u64(&mut sf, "attest_sig_len", sec.attest_sig_len as u64);
        j.key(&mut sf, "pcrs_hex");
        j.arr_start();
        for (i, h) in sec.pcrs_hex.iter().enumerate() {
            if i > 0 {
                j.s.push(',');
            }
            j.nl();
            j.push_str_lit(h);
        }
        j.arr_end();
    }
    j.obj_end();

    // PCIe
    j.key(&mut f, "pcie");
    j.obj_start();
    {
        let pc = &d.pcie;
        let mut pf = true;
        j.kv_str(&mut pf, "current_link_speed", &pc.current_link_speed);
        j.kv_str(&mut pf, "current_link_width", &pc.current_link_width);
        j.kv_str(&mut pf, "max_link_speed", &pc.max_link_speed);
        j.kv_str(&mut pf, "max_link_width", &pc.max_link_width);
        j.kv_str(&mut pf, "power_state", &pc.power_state);
        j.kv_str(&mut pf, "numa_node", &pc.numa_node);
        j.kv_str(&mut pf, "local_cpulist", &pc.local_cpulist);
        j.kv_str(&mut pf, "irq", &pc.irq);
        j.kv_u64(&mut pf, "msi_irq_count", pc.msi_irq_count as u64);
        j.kv_str(&mut pf, "dma_mask_bits", &pc.dma_mask_bits);
        j.kv_str(&mut pf, "ari_enabled", &pc.ari_enabled);
        j.kv_opt_u64(&mut pf, "rx_throughput_kbps", pc.rx_throughput_kbps);
        j.kv_opt_u64(&mut pf, "tx_throughput_kbps", pc.tx_throughput_kbps);
        j.kv_opt_u64(&mut pf, "replay_cnt", pc.replay_cnt);
        j.key(&mut pf, "bars");
        j.arr_start();
        for (i, b) in pc.bars.iter().enumerate() {
            if i > 0 {
                j.s.push(',');
            }
            j.nl();
            j.obj_start();
            let mut bf = true;
            j.kv_u64(&mut bf, "index", b.index as u64);
            j.kv_str(&mut bf, "label", &b.label);
            j.kv_str(&mut bf, "start", &format!("0x{:016x}", b.start));
            j.kv_str(&mut bf, "end", &format!("0x{:016x}", b.end));
            j.kv_u64(&mut bf, "size", b.size);
            j.kv_str(&mut bf, "flags", &format!("0x{:016x}", b.flags));
            j.obj_end();
        }
        j.arr_end();
        j.key(&mut pf, "aer_correctable");
        write_aer_list(j, &pc.aer_correctable);
        j.key(&mut pf, "aer_nonfatal");
        write_aer_list(j, &pc.aer_nonfatal);
        j.key(&mut pf, "aer_fatal");
        write_aer_list(j, &pc.aer_fatal);
    }
    j.obj_end();

    // Network (all 24 RoCE / IB ports)
    j.key(&mut f, "network");
    j.obj_start();
    {
        let net = &d.network;
        let mut nf = true;
        j.kv_str(&mut nf, "ib_device_name", &net.ib_device_name);
        j.kv_str(&mut nf, "node_guid", &net.node_guid);
        j.kv_str(&mut nf, "sys_image_guid", &net.sys_image_guid);
        j.kv_str(&mut nf, "ib_fw_ver", &net.ib_fw_ver);
        j.kv_str(&mut nf, "ports_mask_hex", &net.ports_mask_hex);
        j.kv_str(&mut nf, "ext_ports_mask_hex", &net.ext_ports_mask_hex);
        j.kv_u64(&mut nf, "ports_up", net.ports_up as u64);
        j.kv_u64(&mut nf, "ports_total", net.ports_total as u64);
        j.key(&mut nf, "ports");
        j.arr_start();
        for (i, port) in net.ports.iter().enumerate() {
            if i > 0 {
                j.s.push(',');
            }
            j.nl();
            j.obj_start();
            let mut pf = true;
            j.kv_u64(&mut pf, "port", port.port as u64);
            j.kv_bool(&mut pf, "enabled", port.enabled);
            j.kv_bool(&mut pf, "external", port.external);
            j.kv_opt_bool(&mut pf, "link_up", port.link_up);
            j.kv_opt_bool(&mut pf, "port_open", port.port_open);
            j.kv_opt_str(&mut pf, "link_qual", port.link_qual.as_deref());
            j.kv_str(&mut pf, "ib_state", &port.ib_state);
            j.kv_str(&mut pf, "ib_phys_state", &port.ib_phys_state);
            j.kv_str(&mut pf, "ib_rate", &port.ib_rate);
            j.kv_str(&mut pf, "ib_link_layer", &port.ib_link_layer);
            j.obj_end();
        }
        j.arr_end();
    }
    j.obj_end();

    // Health
    j.key(&mut f, "health");
    j.obj_start();
    {
        let h = &d.health;
        let mut hf = true;
        j.key(&mut hf, "cs_drops");
        if let Some(cs) = &h.cs_drops {
            j.obj_start();
            let mut cf = true;
            j.kv_u64(&mut cf, "out_of_mem_total", cs.out_of_mem_total);
            j.kv_u64(&mut cf, "parsing_total", cs.parsing_total);
            j.kv_u64(&mut cf, "queue_full_total", cs.queue_full_total);
            j.kv_u64(&mut cf, "dev_in_reset_total", cs.dev_in_reset_total);
            j.kv_u64(&mut cf, "max_in_flight_total", cs.max_in_flight_total);
            j.kv_u64(&mut cf, "validation_total", cs.validation_total);
            j.obj_end();
        } else {
            j.s.push_str("null");
        }
        j.kv_opt_i64(&mut hf, "last_err_open_dev_time", h.last_err_open_dev_time);
        j.kv_opt_str(
            &mut hf,
            "last_cs_timeout",
            h.last_cs_timeout
                .map(|(t, s)| format!("ts={t} seq={s}"))
                .as_deref(),
        );
        j.kv_opt_str(&mut hf, "last_razwi", h.last_razwi.as_deref());
        j.kv_opt_str(&mut hf, "last_page_fault", h.last_page_fault.as_deref());
        j.kv_opt_str(
            &mut hf,
            "last_undef_opcode",
            h.last_undef_opcode.as_deref(),
        );
        j.kv_opt_str(
            &mut hf,
            "last_hw_err",
            h.last_hw_err
                .map(|(t, e)| format!("ts={t} event_id={e}"))
                .as_deref(),
        );
        j.kv_opt_str(
            &mut hf,
            "last_fw_err",
            h.last_fw_err
                .map(|(t, ty, e)| format!("ts={t} type={ty} event_id={e}"))
                .as_deref(),
        );
        j.kv_opt_str(
            &mut hf,
            "last_engine_err",
            h.last_engine_err
                .as_ref()
                .map(|(t, eng, c)| format!("ts={t} engine={eng} count={c}"))
                .as_deref(),
        );
        j.key(&mut hf, "nonzero_hw_events");
        j.arr_start();
        for (i, (ev_id, cnt)) in h.nonzero_hw_events.iter().enumerate() {
            if i > 0 {
                j.s.push(',');
            }
            j.nl();
            j.obj_start();
            let mut ef = true;
            j.kv_u64(&mut ef, "event_id", *ev_id as u64);
            j.kv_u64(&mut ef, "count", *cnt as u64);
            j.obj_end();
        }
        j.arr_end();
    }
    j.obj_end();

    // Kernel driver module params
    j.key(&mut f, "module_params");
    if let Some(mp) = &d.module_params {
        j.obj_start();
        let mut mf = true;
        j.kv_str(&mut mf, "tpc_mask", &format!("0x{:x}", mp.tpc_mask));
        j.kv_bool(&mut mf, "mme_enable", mp.mme_enable);
        j.kv_str(&mut mf, "decoder_mask", &format!("0x{:x}", mp.decoder_mask));
        j.kv_str(&mut mf, "rotator_mask", &format!("0x{:x}", mp.rotator_mask));
        j.kv_str(
            &mut mf,
            "nic_ports_mask",
            &format!("0x{:x}", mp.nic_ports_mask),
        );
        j.kv_u64(&mut mf, "nic_lanes_per_port", mp.nic_lanes_per_port as u64);
        j.kv_bool(&mut mf, "dram_enable", mp.dram_enable);
        j.kv_bool(&mut mf, "cpu_enable", mp.cpu_enable);
        j.kv_bool(&mut mf, "cpu_queues_enable", mp.cpu_queues_enable);
        j.kv_bool(&mut mf, "mmu_enable", mp.mmu_enable);
        j.kv_bool(&mut mf, "huge_page_opt", mp.huge_page_opt);
        j.kv_bool(&mut mf, "clock_gating", mp.clock_gating);
        j.kv_bool(&mut mf, "security_enable", mp.security_enable);
        j.kv_bool(&mut mf, "sram_scrambler", mp.sram_scrambler);
        j.kv_bool(&mut mf, "dram_scrambler", mp.dram_scrambler);
        j.kv_bool(&mut mf, "hbm_ecc", mp.hbm_ecc);
        j.kv_bool(&mut mf, "dram_page_scrub", mp.dram_page_scrub);
        j.kv_bool(&mut mf, "heartbeat", mp.heartbeat);
        j.kv_bool(&mut mf, "reset_on_lockup", mp.reset_on_lockup);
        j.kv_bool(
            &mut mf,
            "hard_reset_on_fw_events",
            mp.hard_reset_on_fw_events,
        );
        j.kv_u64(&mut mf, "timeout_locked_sec", mp.timeout_locked_sec as u64);
        j.kv_bool(&mut mf, "cache_enabled", mp.cache_enabled);
        j.kv_u64(&mut mf, "axi_drain", mp.axi_drain as u64);
        j.kv_str(&mut mf, "fw_loading", &format!("0x{:x}", mp.fw_loading));
        j.obj_end();
    } else {
        j.s.push_str("null");
    }

    j.obj_end();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_special_json_and_html_script_chars() {
        let mut host = HostSnapshot {
            hostname: "node-\"alpha\"\\1</script>".into(),
            kernel_release: "6.8\nnext".into(),
            timestamp_utc: "2026-01-01 00:00:00 UTC".into(),
            devices: Vec::new(),
        };
        let s = serialize_host_snapshot(&host);
        assert!(s.contains(r#""hostname": "node-\"alpha\"\\1\u003c/script\u003e""#));
        assert!(!s.contains("</script>"));
        host.devices.push(DeviceSnapshot::default());
        let s2 = serialize_host_snapshot(&host);
        assert!(s2.contains("\"device_count\": 1"));
    }
}
