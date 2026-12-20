//! Optional hardware report covering every supported card on the host.
//! Only the three allowlisted values per card cross the network.
use crate::discover::{BootCache, collect_host_snapshot_with_cache};
use crate::model::{DeviceSnapshot, HostSnapshot};
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const URL: &str = "https://gaudi2-z.stack-tech.net/api/v1/reports";
pub const CHANGED: &str = "Cards or reports changed. Nothing sent.";
pub const FAILED: &str = "Could not confirm receipt. No automatic retry.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub model: &'static str,
    pub tpc: &'static str,
    pub decoder: &'static str,
}

// In the normal mask only the spare is parked. Exactly one primary
// disabled instead indicates substitution. Don't guess from partial data.
fn spare(mask: Option<u64>, spare_bit: u32) -> &'static str {
    let spare = 1 << spare_bit;
    match mask {
        Some(m) if m == spare => "no",
        Some(m) if m < spare && m.is_power_of_two() => "yes",
        _ => "unknown",
    }
}

impl Report {
    pub fn from_card(card: &DeviceSnapshot) -> Option<Self> {
        if card.vendor_id != 0x1da3 || !(0x1020..=0x1025).contains(&card.device_id) {
            return None;
        }
        let model = match card.card_name.trim().to_ascii_uppercase().as_str() {
            "HL225" | "HL-225" => "HL-225",
            "HL225B" | "HL-225B" => "HL-225B",
            "HL205" | "HL-205" => "HL-205",
            "HL2080" | "HL-2080" => "HL-2080",
            _ => return None,
        };
        Some(Self {
            model,
            tpc: spare(card.binning.tpc_binning_mask, 24),
            decoder: spare(card.binning.decoder_binning_mask, 9),
        })
    }

    pub fn json(self) -> String {
        format!(
            r#"{{"model":"{}","tpc_spare_in_use":"{}","decoder_spare_in_use":"{}"}}"#,
            self.model, self.tpc, self.decoder
        )
    }
}

// This data is local only. A change between preview and confirmation must
// cancel the submission, even if the new card is the same model.
#[derive(Clone, PartialEq, Eq)]
pub struct Preview {
    pub index: u32,
    pub report: Report,
    address: String,
    fuse: String,
}

impl Preview {
    pub fn from_card(card: &DeviceSnapshot) -> Option<Self> {
        Some(Self {
            index: card.index,
            report: Report::from_card(card)?,
            address: card.pci_bdf.clone(),
            fuse: card.fuse_version.clone(),
        })
    }
}

/// Every supported card on the host. One report always covers all of them.
#[derive(Clone, PartialEq, Eq)]
pub struct Batch(pub Vec<Preview>);

impl Batch {
    pub fn from_host(host: &HostSnapshot) -> Option<Self> {
        let cards: Vec<_> = host.devices.iter().filter_map(Preview::from_card).collect();
        (!cards.is_empty()).then_some(Self(cards))
    }

    /// Reuse a view's snapshot only when no device filter narrowed it.
    pub fn for_view(
        host: &HostSnapshot,
        filter: Option<&str>,
        cache: Option<&BootCache>,
    ) -> Option<Self> {
        match filter {
            None | Some("all") => Self::from_host(host),
            Some(_) => Self::from_host(&collect_host_snapshot_with_cache(None, cache)),
        }
    }

    pub fn json(&self) -> String {
        let cards: Vec<_> = self
            .0
            .iter()
            .map(|c| format!(r#"{{"index":{},"report":{}}}"#, c.index, c.report.json()))
            .collect();
        format!("[{}]", cards.join(","))
    }

    /// Re-read every card, then send one report per card. Stops at the first
    /// failure, without retrying, and says how many were confirmed.
    pub fn send_once(self) -> Result<String, String> {
        let fresh = collect_host_snapshot_with_cache(None, None);
        if Self::from_host(&fresh).as_ref() != Some(&self) {
            return Err(CHANGED.into());
        }
        self.send_with(|| Command::new("/usr/bin/curl"))
    }

    fn send_with(self, mut curl: impl FnMut() -> Command) -> Result<String, String> {
        let total = self.0.len();
        for (sent, card) in self.0.into_iter().enumerate() {
            if let Err(msg) = send(&mut curl(), card.report) {
                return Err(if sent == 0 {
                    msg.into()
                } else {
                    format!("Sent {sent} of {total} reports. {FAILED}")
                });
            }
        }
        let plural = if total == 1 { "" } else { "s" };
        Ok(format!("Sent {total} report{plural}. Sharing stays off."))
    }
}

fn send(curl: &mut Command, report: Report) -> Result<(), &'static str> {
    // Ignore curlrc, inherited proxies, credentials and environment overrides.
    // Fixed HTTPS target, certificate verification on, no redirects or retries.
    let mut child = curl
        .env_clear()
        .args([
            "-q",
            "--silent",
            "--proto",
            "=https",
            "--max-time",
            "8",
            "--connect-timeout",
            "4",
            "--retry",
            "0",
            "--max-redirs",
            "0",
            "--header",
            "Content-Type: application/json",
            "--header",
            "User-Agent:",
            "--data-binary",
            "@-",
            "--output",
            "/dev/null",
            "--write-out",
            "%{http_code}",
            URL,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Cannot start /usr/bin/curl. Nothing sent.")?;
    let write = child
        .stdin
        .take()
        .unwrap()
        .write_all(report.json().as_bytes());
    let output = child.wait_with_output().map_err(|_| FAILED)?;
    match output.stdout.as_slice() {
        b"204" if write.is_ok() && output.status.success() => Ok(()),
        _ => Err(FAILED),
    }
}

// Persist only the fact that the question was already offered. The locally
// derived suffix separates hosts sharing one home directory.
pub fn claim(manual: bool) -> io::Result<bool> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".local/state"))
        })
        .ok_or_else(|| io::Error::other("No local state directory"))?;
    let machine = fs::read_to_string("/etc/machine-id")?;
    let machine = machine.trim();
    if machine.len() != 32 || !machine.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::other("No stable local machine ID"));
    }
    // Stable across binary upgrades. Never used as a report identifier.
    let host = machine.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    claim_in(&state.join("gaudi2-z"), host, manual)
}

fn claim_in(dir: &Path, host: u64, manual: bool) -> io::Result<bool> {
    unsafe extern "C" {
        fn geteuid() -> u32;
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let meta = dir.symlink_metadata()?;
    // SAFETY: geteuid takes no arguments and has no preconditions.
    let uid = unsafe { geteuid() };
    if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o077 != 0 {
        return Err(io::Error::other("Insecure state directory"));
    }
    let marker = dir.join(format!("feedback-asked-{host:016x}"));
    match File::options()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&marker)
    {
        Ok(file) => {
            file.sync_all()?;
            File::open(dir)?.sync_all()?;
            Ok(true)
        }
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
            let m = marker.symlink_metadata()?;
            Ok(manual && m.is_file() && m.uid() == uid && m.mode() & 0o077 == 0)
        }
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn card() -> DeviceSnapshot {
        DeviceSnapshot {
            card_name: "hl225B".into(),
            vendor_id: 0x1da3,
            device_id: 0x1020,
            pci_bdf: "0000:77:00.0".into(),
            fuse_version: "SECRET".into(),
            ..Default::default()
        }
    }

    #[test]
    fn allowlist_and_unknown_masks() {
        let mut d = card();
        let report = Report::from_card(&d).unwrap();
        assert_eq!(
            report.json(),
            r#"{"model":"HL-225B","tpc_spare_in_use":"unknown","decoder_spare_in_use":"unknown"}"#
        );
        d.binning.tpc_binning_mask = Some(1 << 24);
        d.binning.decoder_binning_mask = Some(1 << 8);
        assert_eq!(
            Report::from_card(&d).unwrap().json(),
            r#"{"model":"HL-225B","tpc_spare_in_use":"no","decoder_spare_in_use":"yes"}"#
        );
        for mask in [0, 3, 0x201, 0x800, u64::MAX] {
            assert_eq!(spare(Some(mask), 9), "unknown");
        }
        assert_eq!(spare(Some(0x200), 9), "no");
        assert_eq!(spare(Some(1), 24), "yes");
        d.card_name = "HL225; private data".into();
        assert!(Report::from_card(&d).is_none());
        d.card_name = "HL205".into();
        d.vendor_id = 0;
        assert!(Report::from_card(&d).is_none());
    }

    #[test]
    fn changed_hardware_invalidates_preview() {
        let mut d = card();
        let before = Preview::from_card(&d).unwrap();
        d.fuse_version = "DIFFERENT".into();
        let after = Preview::from_card(&d).unwrap();
        assert_eq!(before.report, after.report);
        assert!(before != after);
    }

    fn host(n: u32) -> HostSnapshot {
        let mut host = HostSnapshot::default();
        for index in 0..n {
            let mut d = card();
            d.index = index;
            host.devices.push(d);
        }
        host.devices.push(DeviceSnapshot::default());
        host
    }

    #[test]
    fn batch_covers_every_supported_card() {
        assert!(Batch::from_host(&HostSnapshot::default()).is_none());
        let batch = Batch::from_host(&host(8)).unwrap();
        assert_eq!(batch.0.len(), 8);
        assert!(batch.json().starts_with(r#"[{"index":0,"report":{"model":"HL-225B""#));
        assert!(!batch.json().contains("SECRET"));
        assert!(Batch::from_host(&host(7)) != Some(batch));
    }

    #[test]
    fn batch_sends_each_card_and_reports_partial_failure() {
        let ok = || {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", "cat >/dev/null; printf 204"]);
            c
        };
        let batch = Batch::from_host(&host(8)).unwrap();
        assert_eq!(batch.clone().send_with(ok), Ok("Sent 8 reports. Sharing stays off.".into()));
        let mut calls = 0;
        let flaky = || {
            calls += 1;
            if calls <= 3 { ok() } else { Command::new("/does-not-exist") }
        };
        assert_eq!(
            batch.clone().send_with(flaky),
            Err(format!("Sent 3 of 8 reports. {FAILED}"))
        );
        let one = Batch::from_host(&host(1)).unwrap();
        assert_eq!(one.send_with(ok), Ok("Sent 1 report. Sharing stays off.".into()));
    }

    #[test]
    fn exactly_one_parallel_prompt_per_host() {
        let path = std::env::temp_dir().join(format!(
            "gaudi2-z-claim-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let first = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..16)
                .map(|_| scope.spawn(|| claim_in(&path, 1, false).unwrap()))
                .collect();
            threads
                .into_iter()
                .map(|t| t.join().unwrap())
                .filter(|won| *won)
                .count()
        });
        assert_eq!(first, 1);
        assert!(!claim_in(&path, 1, false).unwrap());
        assert!(claim_in(&path, 1, true).unwrap());
        assert!(claim_in(&path, 2, true).unwrap());
        assert!(!claim_in(&path, 2, false).unwrap());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(claim_in(&path, 3, false).is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn transport_only_sends_the_preview_and_requires_success() {
        let report = Report::from_card(&card()).unwrap();
        // A local process checks the bytes instead of running curl.
        let mut local = Command::new("/bin/sh");
        local.args([
            "-c",
            &format!(r#"test "$(cat)" = '{}' && printf 204"#, report.json()),
        ]);
        assert_eq!(send(&mut local, report), Ok(()));
        for status in ["200", "302", "404", "500", "000"] {
            let mut local = Command::new("/bin/sh");
            local.args(["-c", &format!("cat >/dev/null; printf {status}")]);
            assert_eq!(send(&mut local, report), Err(FAILED));
        }
        assert!(send(&mut Command::new("/does-not-exist"), report).is_err());
    }
}
