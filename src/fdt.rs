//! Minimal zero-dependency Flattened Device Tree (FDT / DTB) parser for
//! `HL_PASSTHROUGH_VERSIONS`.

const FDT_MAGIC: u32 = 0xd00d_feed;
const FDT_BEGIN_NODE: u32 = 1;
const FDT_END_NODE: u32 = 2;
const FDT_PROP: u32 = 3;
const FDT_NOP: u32 = 4;
const FDT_END: u32 = 9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FdtProperty {
    pub path: String,
    pub name: String,
    pub value: String,
}

fn be32(buf: &[u8], off: usize) -> Option<u32> {
    let b = buf.get(off..off + 4)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn cstr_at(buf: &[u8], off: usize) -> Option<(String, usize)> {
    let rest = buf.get(off..)?;
    let nul = rest.iter().position(|&b| b == 0)?;
    let s = String::from_utf8_lossy(&rest[..nul]).to_string();
    Some((s, off + nul + 1))
}

pub fn parse_fdt_properties(buf: &[u8]) -> Vec<FdtProperty> {
    if buf.len() < 40 || be32(buf, 0) != Some(FDT_MAGIC) {
        return Vec::new();
    }
    let total_size = be32(buf, 4).unwrap_or(0) as usize;
    let off_struct = be32(buf, 8).unwrap_or(0) as usize;
    let off_strings = be32(buf, 12).unwrap_or(0) as usize;
    let size_strings = be32(buf, 32).unwrap_or(0) as usize;
    let size_struct = be32(buf, 36).unwrap_or(0) as usize;

    let bound = total_size.min(buf.len());
    if off_struct > bound || off_strings > bound || off_struct + size_struct > bound {
        return Vec::new();
    }
    let strings_end = (off_strings + size_strings).min(bound);

    let mut out = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut pos = off_struct;
    let struct_end = off_struct + size_struct;

    while pos + 4 <= struct_end {
        let tok = match be32(buf, pos) {
            Some(t) => t,
            None => break,
        };
        pos += 4;
        match tok {
            FDT_BEGIN_NODE => {
                let (name, next) = match cstr_at(buf, pos) {
                    Some(v) => v,
                    None => break,
                };
                pos = (next + 3) & !3;
                stack.push(name);
            }
            FDT_END_NODE => {
                stack.pop();
            }
            FDT_PROP => {
                let len = match be32(buf, pos) {
                    Some(v) => v as usize,
                    None => break,
                };
                let nameoff = match be32(buf, pos + 4) {
                    Some(v) => v as usize,
                    None => break,
                };
                pos += 8;
                if pos + len > struct_end {
                    break;
                }
                let val_bytes = &buf[pos..pos + len];
                pos = (pos + len + 3) & !3;

                let prop_name = if off_strings + nameoff < strings_end {
                    cstr_at(&buf[..strings_end], off_strings + nameoff)
                        .map(|(s, _)| s)
                        .unwrap_or_default()
                } else {
                    String::new()
                };

                let node_path = format!(
                    "/{}",
                    stack
                        .iter()
                        .filter(|s| !s.is_empty())
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("/")
                );

                let value = format_prop_value(val_bytes);
                out.push(FdtProperty {
                    path: node_path,
                    name: prop_name,
                    value,
                });
            }
            FDT_NOP => {}
            FDT_END => break,
            _ => break,
        }
    }

    out
}

fn format_prop_value(raw: &[u8]) -> String {
    if raw.is_empty() {
        return String::new();
    }
    if raw.last() == Some(&0)
        && raw
            .iter()
            .all(|&b| b == 0 || b == b'\n' || b == b'\r' || b == b'\t' || (32..127).contains(&b))
    {
        let trimmed = raw
            .split(|&b| b == 0)
            .filter(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).trim().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        return trimmed;
    }
    let mut hex = String::with_capacity(raw.len() * 2 + 2);
    hex.push_str("0x");
    for b in raw {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_fdt() {
        let mut dt_struct = Vec::new();
        // Root node ""
        dt_struct.extend_from_slice(&FDT_BEGIN_NODE.to_be_bytes());
        dt_struct.extend_from_slice(&[0, 0, 0, 0]);
        // Child node "uboot"
        dt_struct.extend_from_slice(&FDT_BEGIN_NODE.to_be_bytes());
        dt_struct.extend_from_slice(b"uboot\0\0\0");
        // Prop "component" = "U-Boot 2026.01\0"
        let val = b"U-Boot 2026.01\0";
        dt_struct.extend_from_slice(&FDT_PROP.to_be_bytes());
        dt_struct.extend_from_slice(&(val.len() as u32).to_be_bytes());
        dt_struct.extend_from_slice(&0u32.to_be_bytes()); // nameoff 0
        dt_struct.extend_from_slice(val);
        while dt_struct.len() % 4 != 0 {
            dt_struct.push(0);
        }
        dt_struct.extend_from_slice(&FDT_END_NODE.to_be_bytes());
        dt_struct.extend_from_slice(&FDT_END_NODE.to_be_bytes());
        dt_struct.extend_from_slice(&FDT_END.to_be_bytes());

        let dt_strings = b"component\0";
        let off_struct = 40u32;
        let off_strings = off_struct + dt_struct.len() as u32;
        let total = off_strings + dt_strings.len() as u32;

        let mut blob = Vec::new();
        for w in [
            FDT_MAGIC,
            total,
            off_struct,
            off_strings,
            40,
            17,
            16,
            0,
            dt_strings.len() as u32,
            dt_struct.len() as u32,
        ] {
            blob.extend_from_slice(&w.to_be_bytes());
        }
        blob.extend_from_slice(&dt_struct);
        blob.extend_from_slice(dt_strings);

        let props = parse_fdt_properties(&blob);
        assert_eq!(props.len(), 1);
        assert_eq!(props[0].path, "/uboot");
        assert_eq!(props[0].name, "component");
        assert_eq!(props[0].value, "U-Boot 2026.01");
    }
}
