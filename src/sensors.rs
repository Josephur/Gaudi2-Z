//! Linux `hwmon` sensor collector with board-aware Gaudi 2 (`HL225` / `HL225B` / `HL205`) labels.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Sentinel value returned by some Habana hwmon `*_highest` attributes when unsupported.
const INVALID_SENTINEL: i64 = -2_147_483;

#[derive(Debug, Clone)]
pub struct TempSensor {
    pub index: u32,
    pub label: String,
    pub group: String,
    pub input_c: f64,
    pub highest_c: Option<f64>,
    pub crit_c: Option<f64>,
    pub offset_c: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct VoltageSensor {
    pub index: u32,
    pub label: String,
    pub group: String,
    pub input_v: f64,
    pub highest_v: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct CurrentSensor {
    pub index: u32,
    pub label: String,
    pub input_a: f64,
    pub highest_a: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct PowerSensor {
    pub index: u32,
    pub label: String,
    pub input_w: f64,
    pub highest_w: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct HwmonSnapshot {
    pub hwmon_name: String,
    pub hwmon_path: String,
    pub labels_verified: bool,
    pub temps: Vec<TempSensor>,
    pub voltages: Vec<VoltageSensor>,
    pub currents: Vec<CurrentSensor>,
    pub powers: Vec<PowerSensor>,
}

fn read_i64(path: &Path) -> Option<i64> {
    fs::read_to_string(path).ok()?.trim().parse::<i64>().ok()
}

fn valid_reading(v: i64) -> Option<i64> {
    if v <= INVALID_SENTINEL || v == i32::MIN as i64 {
        None
    } else {
        Some(v)
    }
}

/// Verified `HL225` / `HL225B` temperature channel labels from Habana `hl_sensors.conf`.
fn hl225_temp_label(index: u32) -> (&'static str, &'static str) {
    match index {
        1 => ("On-Chip DCORE0", "On-Die"),
        2 => ("On-Chip DCORE1", "On-Die"),
        3 => ("On-Chip DCORE2", "On-Die"),
        4 => ("On-Chip DCORE3", "On-Die"),
        5 => ("HBM 0", "HBM"),
        6 => ("HBM 1", "HBM"),
        7 => ("HBM 2", "HBM"),
        8 => ("HBM 3", "HBM"),
        9 => ("HBM 4", "HBM"),
        10 => ("HBM 5", "HBM"),
        11 => ("On-Chip TD 0", "Thermal Diode"),
        12 => ("On-Chip TD 1", "Thermal Diode"),
        13 => ("On-Chip TD 2", "Thermal Diode"),
        14 => ("On-Chip TD 3", "Thermal Diode"),
        15 => ("On-Board 2 Top", "Board"),
        16 => ("On-Board 01 Top", "Board"),
        17 => ("On-Board 01 Bot", "Board"),
        18 => ("On-Board 23 Top", "Board"),
        19 => ("On-Board 23 Bot", "Board"),
        20 => ("CPLD", "VRM / CPLD"),
        21 => ("VRM 1", "VRM / CPLD"),
        22 => ("VRM 2", "VRM / CPLD"),
        _ => ("Temp Sensor", "Other"),
    }
}

fn hl225_voltage_label(index: u32) -> (String, &'static str) {
    match index {
        0..=18 => (format!("On-Die PVT {index:02}"), "On-Die PVT"),
        19 => ("ADC 54V Input".to_string(), "Board Supply"),
        20 => ("Rail in20 (54V)".to_string(), "Board Supply"),
        21 => ("Rail in21 (13.5V)".to_string(), "Board Supply"),
        22 => ("Rail in22 (13.5V)".to_string(), "Board Supply"),
        33 => ("CPLD HIMON".to_string(), "Board Supply"),
        _ => (format!("Rail in{index}"), "Board Supply"),
    }
}

fn hl225_current_label(index: u32) -> String {
    match index {
        2 => "ADC 12V1 Current".to_string(),
        _ => format!("Rail curr{index}"),
    }
}

fn parse_channel_index(fname: &str, prefix: &str, suffix: &str) -> Option<u32> {
    let mid = fname.strip_prefix(prefix)?.strip_suffix(suffix)?;
    mid.parse::<u32>().ok()
}

pub fn collect_hwmon(device_sysfs: &Path) -> Option<HwmonSnapshot> {
    let hwmon_root = device_sysfs.join("hwmon");
    let entries = fs::read_dir(&hwmon_root).ok()?;
    let hwmon_dir = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| p.is_dir())?;

    let hwmon_name = fs::read_to_string(hwmon_dir.join("name"))
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    let mut temp_ids: BTreeMap<u32, ()> = BTreeMap::new();
    let mut in_ids: BTreeMap<u32, ()> = BTreeMap::new();
    let mut curr_ids: BTreeMap<u32, ()> = BTreeMap::new();
    let mut power_ids: BTreeMap<u32, ()> = BTreeMap::new();

    if let Ok(files) = fs::read_dir(&hwmon_dir) {
        for entry in files.filter_map(|e| e.ok()) {
            let fname = entry.file_name().to_string_lossy().to_string();
            if let Some(i) = parse_channel_index(&fname, "temp", "_input") {
                temp_ids.insert(i, ());
            } else if let Some(i) = parse_channel_index(&fname, "in", "_input") {
                in_ids.insert(i, ());
            } else if let Some(i) = parse_channel_index(&fname, "curr", "_input") {
                curr_ids.insert(i, ());
            } else if let Some(i) = parse_channel_index(&fname, "power", "_input") {
                power_ids.insert(i, ());
            }
        }
    }

    let is_hl225_family = hwmon_name.starts_with("HL225") || hwmon_name.starts_with("HL288");
    let labels_verified = is_hl225_family && temp_ids.len() == 22;

    let mut snap = HwmonSnapshot {
        hwmon_name: hwmon_name.clone(),
        hwmon_path: hwmon_dir.to_string_lossy().to_string(),
        labels_verified,
        ..Default::default()
    };

    for &idx in temp_ids.keys() {
        let Some(raw) = read_i64(&hwmon_dir.join(format!("temp{idx}_input")))
            .and_then(valid_reading)
        else {
            continue;
        };
        let highest = read_i64(&hwmon_dir.join(format!("temp{idx}_highest")))
            .and_then(valid_reading)
            .map(|v| v as f64 / 1000.0);
        let crit = read_i64(&hwmon_dir.join(format!("temp{idx}_crit")))
            .and_then(valid_reading)
            .map(|v| v as f64 / 1000.0);
        let offset = read_i64(&hwmon_dir.join(format!("temp{idx}_offset")))
            .and_then(valid_reading)
            .map(|v| v as f64 / 1000.0);

        let sys_label = fs::read_to_string(hwmon_dir.join(format!("temp{idx}_label")))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let (label, group) = if let Some(lbl) = sys_label {
            (lbl, "Sensor".to_string())
        } else if labels_verified {
            let (l, g) = hl225_temp_label(idx);
            (l.to_string(), g.to_string())
        } else {
            (format!("temp{idx}"), "Thermal".to_string())
        };

        snap.temps.push(TempSensor {
            index: idx,
            label,
            group,
            input_c: raw as f64 / 1000.0,
            highest_c: highest,
            crit_c: crit,
            offset_c: offset,
        });
    }

    for &idx in in_ids.keys() {
        let Some(raw) = read_i64(&hwmon_dir.join(format!("in{idx}_input")))
            .and_then(valid_reading)
        else {
            continue;
        };
        let highest = read_i64(&hwmon_dir.join(format!("in{idx}_highest")))
            .and_then(valid_reading)
            .filter(|&v| v > 0)
            .map(|v| v as f64 / 1000.0);
        let (label, group) = if is_hl225_family && in_ids.len() >= 20 {
            let (l, g) = hl225_voltage_label(idx);
            (l, g.to_string())
        } else {
            (format!("in{idx}"), "Voltage".to_string())
        };
        snap.voltages.push(VoltageSensor {
            index: idx,
            label,
            group,
            input_v: raw as f64 / 1000.0,
            highest_v: highest,
        });
    }

    for &idx in curr_ids.keys() {
        let Some(raw) = read_i64(&hwmon_dir.join(format!("curr{idx}_input")))
            .and_then(valid_reading)
        else {
            continue;
        };
        let highest = read_i64(&hwmon_dir.join(format!("curr{idx}_highest")))
            .and_then(valid_reading)
            .map(|v| v as f64 / 1000.0);
        let label = if is_hl225_family {
            hl225_current_label(idx)
        } else {
            format!("curr{idx}")
        };
        snap.currents.push(CurrentSensor {
            index: idx,
            label,
            input_a: raw as f64 / 1000.0,
            highest_a: highest,
        });
    }

    for &idx in power_ids.keys() {
        let Some(raw) = read_i64(&hwmon_dir.join(format!("power{idx}_input")))
            .and_then(valid_reading)
        else {
            continue;
        };
        // Note: Habana's habanalabs hwmon driver reports power1_input in milliwatts
        // (verified against HL_INFO_POWER ioctl and Habana's hl_sensors.conf compute rule).
        let highest = read_i64(&hwmon_dir.join(format!("power{idx}_input_highest")))
            .and_then(valid_reading)
            .map(|v| v as f64 / 1000.0);
        let label = if is_hl225_family && idx == 1 {
            "54V Power Draw".to_string()
        } else {
            format!("Power {idx}")
        };
        snap.powers.push(PowerSensor {
            index: idx,
            label,
            input_w: raw as f64 / 1000.0,
            highest_w: highest,
        });
    }

    Some(snap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_habana_invalid_sentinel() {
        assert_eq!(valid_reading(-2_147_483), None);
        assert_eq!(valid_reading(32_500), Some(32_500));
    }

    #[test]
    fn maps_hl225_temp_labels() {
        assert_eq!(hl225_temp_label(1), ("On-Chip DCORE0", "On-Die"));
        assert_eq!(hl225_temp_label(5), ("HBM 0", "HBM"));
        assert_eq!(hl225_temp_label(20), ("CPLD", "VRM / CPLD"));
        assert_eq!(hl225_temp_label(22), ("VRM 2", "VRM / CPLD"));
    }
}
