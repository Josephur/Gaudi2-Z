//! Habana Labs board EEPROM parser (layout versions 1–7) with IEEE CRC-32 validation.

#[derive(Debug, Clone, Default)]
pub struct MacRange {
    pub slot: usize,
    pub base_mac: String,
    pub count: u16,
}

#[derive(Debug, Clone, Default)]
pub struct EepromInfo {
    pub raw_len: usize,
    pub layout_version: u8,
    pub ddr_type_speed_raw: u16,
    pub pcie_gen: u8,
    pub max_freq_mhz: u16,
    pub production_serial: String,
    pub pcb_assembly_ver: String,
    pub pcb_ver: String,
    pub vendor_system_product: String,
    pub board_description: String,
    pub pcb_part_number: String,
    pub adc_calibration: u16,
    pub hl_revision: u8,
    pub max_power_watts: u16,
    pub system_product_hl: u16,
    pub conf_data_version: Option<u32>,
    pub pldm_package_version: Option<u32>,
    pub section1_crc_stored: u32,
    pub section1_crc_calc: u32,
    pub section1_crc_ok: bool,
    pub section2_crc_stored: Option<u32>,
    pub section2_crc_calc: Option<u32>,
    pub section2_crc_ok: Option<bool>,
    pub mac_ranges: Vec<MacRange>,
}

fn read_u16_le(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

fn read_ascii(buf: &[u8], off: usize, len: usize) -> String {
    let slice = &buf[off..off + len];
    let end = slice
        .iter()
        .position(|&b| b == 0 || b == 0xff)
        .unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

/// Standard IEEE 802.3 CRC-32 (zlib `crc32(0, data, len)`).
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

pub fn parse_eeprom(buf: &[u8]) -> Option<EepromInfo> {
    if buf.len() < 256 {
        return None;
    }
    let layout_version = buf[0];
    if layout_version == 0 || layout_version == 0xff {
        return None;
    }

    let mut info = EepromInfo {
        raw_len: buf.len(),
        layout_version,
        ddr_type_speed_raw: read_u16_le(buf, 0x01),
        pcie_gen: buf[0x03],
        max_freq_mhz: read_u16_le(buf, 0x04),
        production_serial: read_ascii(buf, 0x08, 16),
        pcb_assembly_ver: read_ascii(buf, 0x18, 4),
        pcb_ver: read_ascii(buf, 0x1c, 4),
        vendor_system_product: read_ascii(buf, 0x20, 16),
        board_description: read_ascii(buf, 0x30, 64),
        pcb_part_number: read_ascii(buf, 0x70, 16),
        adc_calibration: read_u16_le(buf, 0x80),
        ..Default::default()
    };

    if layout_version >= 7 {
        // Layout v7 places Conf Data Version at 0x92..0x96 and PLDM pkg version at 0x96..0x9a.
        let cnf = read_u32_le(buf, 0x92);
        let pldm = u32::from_be_bytes([buf[0x96], buf[0x97], buf[0x98], buf[0x99]]);
        if cnf != 0 && cnf != 0xffff_ffff {
            info.conf_data_version = Some(cnf);
        }
        if pldm != 0 && pldm != 0xffff_ffff {
            info.pldm_package_version = Some(pldm);
        }
    }

    if layout_version >= 3 {
        info.hl_revision = buf[0xf0];
        info.max_power_watts = read_u16_le(buf, 0xf1);
        info.system_product_hl = read_u16_le(buf, 0xf3);
    } else {
        // Legacy v1/v2 layout stored 1-byte max power at 0x06.
        info.max_power_watts = buf[0x06] as u16;
    }

    // Section 1 CRC covers bytes [0..248], stored at [248..252].
    let s1_stored = read_u32_le(buf, 0xf8);
    let s1_calc = crc32_ieee(&buf[0..248]);
    info.section1_crc_stored = s1_stored;
    info.section1_crc_calc = s1_calc;
    info.section1_crc_ok = s1_stored == s1_calc;

    // Section 2 (offset 256..512): up to 31 MAC blocks (6B reversed MAC + 2B count) + CRC at 0x1f8.
    if buf.len() >= 512 {
        let s2_stored = read_u32_le(buf, 0x1f8);
        let s2_calc = crc32_ieee(&buf[256..504]);
        info.section2_crc_stored = Some(s2_stored);
        info.section2_crc_calc = Some(s2_calc);
        info.section2_crc_ok = Some(s2_stored == s2_calc);

        for slot in 0..31 {
            let off = 256 + slot * 8;
            let mac = &buf[off..off + 6];
            let count = read_u16_le(buf, off + 6);
            let all_zero = mac.iter().all(|&b| b == 0) && count == 0;
            let all_ff = mac.iter().all(|&b| b == 0xff);
            if !all_zero && !all_ff {
                info.mac_ranges.push(MacRange {
                    slot: slot + 1,
                    base_mac: format!(
                        "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
                        mac[5], mac[4], mac[3], mac[2], mac[1], mac[0]
                    ),
                    count,
                });
            }
        }
    }

    Some(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_v4_eeprom_and_verifies_crc() {
        let mut buf = vec![0u8; 512];
        buf[0] = 4; // layout v4
        buf[1..3].copy_from_slice(&0x1cf3u16.to_le_bytes());
        buf[3] = 4; // PCIe Gen4
        buf[4..6].copy_from_slice(&1800u16.to_le_bytes());
        buf[0x08..0x12].copy_from_slice(b"TESTSERIAL");
        buf[0x18..0x1b].copy_from_slice(b"V3A");
        buf[0x1c..0x1f].copy_from_slice(b"R0F");
        buf[0x20..0x29].copy_from_slice(b"F08GL0000");
        buf[0x30..0x36].copy_from_slice(b"HL2080");
        buf[0x70..0x79].copy_from_slice(b"142000001");
        buf[0x80..0x82].copy_from_slice(&0x8305u16.to_le_bytes());
        buf[0xf0] = 1;
        buf[0xf1..0xf3].copy_from_slice(&550u16.to_le_bytes());
        buf[0xf3..0xf5].copy_from_slice(&225u16.to_le_bytes());
        let crc1 = crc32_ieee(&buf[0..248]);
        buf[0xf8..0xfc].copy_from_slice(&crc1.to_le_bytes());

        // MAC1 reversed: 68:93:2e:07:76:5a, count 48
        buf[0x100..0x106].copy_from_slice(&[0x5a, 0x76, 0x07, 0x2e, 0x93, 0x68]);
        buf[0x106..0x108].copy_from_slice(&48u16.to_le_bytes());
        let crc2 = crc32_ieee(&buf[256..504]);
        buf[0x1f8..0x1fc].copy_from_slice(&crc2.to_le_bytes());

        let parsed = parse_eeprom(&buf).expect("valid v4 eeprom");
        assert_eq!(parsed.layout_version, 4);
        assert_eq!(parsed.pcie_gen, 4);
        assert_eq!(parsed.max_freq_mhz, 1800);
        assert_eq!(parsed.production_serial, "TESTSERIAL");
        assert_eq!(parsed.pcb_assembly_ver, "V3A");
        assert_eq!(parsed.pcb_ver, "R0F");
        assert_eq!(parsed.board_description, "HL2080");
        assert_eq!(parsed.max_power_watts, 550);
        assert_eq!(parsed.system_product_hl, 225);
        assert!(parsed.section1_crc_ok);
        assert_eq!(parsed.section2_crc_ok, Some(true));
        assert_eq!(parsed.mac_ranges.len(), 1);
        assert_eq!(parsed.mac_ranges[0].base_mac, "68:93:2e:07:76:5a");
        assert_eq!(parsed.mac_ranges[0].count, 48);
    }
}
