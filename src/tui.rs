//! Zero-dependency interactive CPU-Z style Terminal UI (`--tui`).
//!
//! Uses Linux `termios` raw mode, `TIOCGWINSZ` window sizing, and `poll(2)` for
//! snappy keyboard navigation and live auto-refresh, with an RAII guard that
//! always restores the user's terminal state on exit.

use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

use crate::discover::{BootCache, collect_host_snapshot_with_cache};
use crate::model::HostSnapshot;
use crate::render_text::{ASCII_LOGO, Palette, Tab, render_tab_lines};

const STDIN_FD: i32 = 0;
const STDOUT_FD: i32 = 1;
const TCSANOW: i32 = 0;
const ISIG: u32 = 0x0001;
const ICANON: u32 = 0x0002;
const ECHO: u32 = 0x0008;
const TIOCGWINSZ: usize = 0x5413;
const POLLIN: i16 = 0x0001;

#[repr(C)]
#[derive(Clone, Copy)]
struct Termios {
    c_iflag: u32,
    c_oflag: u32,
    c_cflag: u32,
    c_lflag: u32,
    c_line: u8,
    c_cc: [u8; 32],
    c_ispeed: u32,
    c_ospeed: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct WinSize {
    ws_row: u16,
    ws_col: u16,
    ws_xpixel: u16,
    ws_ypixel: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

unsafe extern "C" {
    fn isatty(fd: i32) -> i32;
    fn tcgetattr(fd: i32, termios_p: *mut Termios) -> i32;
    fn tcsetattr(fd: i32, optional_actions: i32, termios_p: *const Termios) -> i32;
    fn ioctl(fd: i32, request: usize, ...) -> i32;
    fn poll(fds: *mut PollFd, nfds: usize, timeout: i32) -> i32;
}

pub fn stdout_is_tty() -> bool {
    unsafe { isatty(STDOUT_FD) != 0 && isatty(STDIN_FD) != 0 }
}

fn term_size() -> (usize, usize) {
    let mut ws = WinSize::default();
    let rc = unsafe { ioctl(STDOUT_FD, TIOCGWINSZ, &mut ws as *mut WinSize) };
    if rc == 0 && ws.ws_row >= 12 && ws.ws_col >= 40 {
        (ws.ws_row as usize, ws.ws_col as usize)
    } else {
        (36, 100)
    }
}

struct RawTermGuard {
    orig: Termios,
}

impl RawTermGuard {
    fn enter() -> io::Result<Self> {
        let mut orig: Termios = unsafe { std::mem::zeroed() };
        if unsafe { tcgetattr(STDIN_FD, &mut orig) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let mut raw = orig;
        raw.c_lflag &= !(ICANON | ECHO | ISIG);
        raw.c_cc[6] = 1; // VMIN
        raw.c_cc[5] = 0; // VTIME
        if unsafe { tcsetattr(STDIN_FD, TCSANOW, &raw) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let mut out = io::stdout();
        // Enter alternate screen buffer + hide cursor
        let _ = out.write_all(b"\x1b[?1049h\x1b[?25l\x1b[2J");
        let _ = out.flush();
        Ok(Self { orig })
    }
}

impl Drop for RawTermGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = tcsetattr(STDIN_FD, TCSANOW, &self.orig);
        }
        let mut out = io::stdout();
        let _ = out.write_all(b"\x1b[?25h\x1b[?1049l");
        let _ = out.flush();
    }
}

enum Key {
    Char(u8),
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    BackTab,
    None,
}

fn read_key(timeout_ms: i32) -> Key {
    let mut pfd = PollFd {
        fd: STDIN_FD,
        events: POLLIN,
        revents: 0,
    };
    let ready = unsafe { poll(&mut pfd, 1, timeout_ms) };
    if ready <= 0 || (pfd.revents & POLLIN) == 0 {
        return Key::None;
    }
    let mut buf = [0u8; 8];
    let n = io::stdin().read(&mut buf).unwrap_or(0);
    if n == 0 {
        return Key::None;
    }
    if buf[0] == 0x1b && n >= 3 && buf[1] == b'[' {
        return match buf[2] {
            b'A' => Key::Up,
            b'B' => Key::Down,
            b'C' => Key::Right,
            b'D' => Key::Left,
            b'Z' => Key::BackTab,
            b'H' => Key::Home,
            b'F' => Key::End,
            b'5' => Key::PageUp,
            b'6' => Key::PageDown,
            _ => Key::None,
        };
    }
    // A paste starting with y must not count as a confirmation.
    if n > 1 && matches!(buf[0], b'y' | b'Y') {
        return Key::None;
    }
    Key::Char(buf[0])
}

pub fn feedback_cli(host: &HostSnapshot) -> Result<(), &'static str> {
    if !stdout_is_tty() {
        return Err("--feedback requires interactive input and output");
    }
    let _guard = RawTermGuard::enter().map_err(|_| "Cannot open interactive terminal")?;
    feedback_prompt(host, 0, true).map(|_| ())
}

fn feedback_prompt(
    host: &HostSnapshot,
    selected: usize,
    manual: bool,
) -> Result<bool, &'static str> {
    use crate::feedback::{Preview, SENT, claim};

    if !stdout_is_tty() {
        return Ok(false);
    }
    let cards: Vec<_> = host.devices.iter().filter_map(Preview::from_card).collect();
    if cards.is_empty() {
        return if manual { Err("No supported Gaudi 2 card detected.") } else { Ok(false) };
    }
    let mut pos = cards.iter().position(|card| host.devices.get(selected)
        .is_some_and(|d| d.index == card.index)).unwrap_or(0);
    match claim(manual) {
        Ok(true) => {}
        _ if manual => return Err("Cannot save a private prompt marker. Nothing sent."),
        _ => return Ok(false),
    }
    let mut out = io::stdout();
    loop {
        let card = &cards[pos];
        let report = card.report;
        let choice = if cards.len() > 1 { "    [ / ] Change card" } else { "" };
        write!(out, "\x1b[2J\x1b[HShare one Gaudi 2 hardware report?\r\n\
            Help the community learn how often spare cores are used.\r\n\
            Only these three values go to gaudi2-z.stack-tech.net.\r\n\r\n\
            Board model          {}\r\n\
            TPC spare in use     {}\r\n\
            Decoder spare in use {}\r\n\r\n\
            No serial numbers, hostnames or raw fuse data.\r\n\
            Cloudflare sees your IP. We store grouped counts only.\r\n\
            Selected card #{} (local only){}\r\n\
            Send once? [y/N]  Enter or Esc declines. We won't ask again. ",
            report.model, report.tpc, report.decoder, card.index, choice)
        .and_then(|_| out.flush()).map_err(|_| "Cannot show report. Nothing sent.")?;
        match read_key(120_000) {
            Key::Char(b'[') => pos = (pos + cards.len() - 1) % cards.len(),
            Key::Char(b']') => pos = (pos + 1) % cards.len(),
            Key::Char(b'q' | b'Q' | 3) => return Ok(true),
            Key::Char(b'y' | b'Y') => {
                let _ = write!(out, "\r\nSending once...").and_then(|_| out.flush());
                let result = card.clone().send_once();
                let msg = result.err().unwrap_or(SENT);
                let _ = write!(out, "\r\n{msg}  Press any key.").and_then(|_| out.flush());
                read_key(5_000);
                return result.map(|_| false);
            }
            _ => return Ok(false),
        }
    }
}

pub fn run_tui(
    mut host: HostSnapshot,
    cache: BootCache,
    device_filter: Option<&str>,
    initial_tab: Option<Tab>,
    color: bool,
) -> io::Result<()> {
    let _guard = RawTermGuard::enter()?;
    if feedback_prompt(&host, 0, false).unwrap_or(false) {
        return Ok(());
    }
    let mut dev_idx: usize = 0;
    let mut tab = initial_tab.unwrap_or(if host.devices.len() > 1 {
        Tab::Fleet
    } else {
        Tab::Asic
    });
    let mut scroll: usize = 0;
    let mut auto_refresh = false;
    let mut last_refresh = Instant::now();
    let mut status_msg = String::new();

    loop {
        if auto_refresh && last_refresh.elapsed() >= Duration::from_secs(2) {
            host = collect_host_snapshot_with_cache(device_filter, Some(&cache));
            if dev_idx >= host.devices.len() {
                dev_idx = 0;
            }
            last_refresh = Instant::now();
        }

        let (rows, cols) = term_size();
        let body_lines = render_tab_lines(&host, dev_idx, tab, color);
        let chrome_rows = 6usize;
        let view_rows = rows.saturating_sub(chrome_rows).max(4);
        let max_scroll = body_lines.len().saturating_sub(view_rows);
        if scroll > max_scroll {
            scroll = max_scroll;
        }

        draw_frame(
            &host,
            dev_idx,
            tab,
            &body_lines,
            scroll,
            view_rows,
            cols,
            auto_refresh,
            &status_msg,
            color,
        )?;
        status_msg.clear();

        match read_key(200) {
            Key::Char(b'q') | Key::Char(b'Q') | Key::Char(3) => break,
            Key::Char(b'f') => match feedback_prompt(&host, dev_idx, true) {
                Ok(true) => break,
                Ok(false) => {}
                Err(msg) => status_msg = msg.to_owned(),
            },
            Key::Char(b'0') => {
                tab = Tab::Fleet;
                scroll = 0;
            }
            Key::Char(c @ b'1'..=b'9') => {
                let idx = (c - b'0') as usize;
                tab = Tab::ALL[idx];
                scroll = 0;
            }
            Key::Right | Key::Char(b'\t') | Key::Char(b'l') => {
                let pos = Tab::ALL.iter().position(|&t| t == tab).unwrap_or(1);
                tab = Tab::ALL[(pos + 1) % Tab::ALL.len()];
                scroll = 0;
            }
            Key::Left | Key::BackTab | Key::Char(b'h') => {
                let pos = Tab::ALL.iter().position(|&t| t == tab).unwrap_or(1);
                tab = Tab::ALL[(pos + Tab::ALL.len() - 1) % Tab::ALL.len()];
                scroll = 0;
            }
            Key::Char(b']') | Key::Char(b'n') => {
                if !host.devices.is_empty() {
                    dev_idx = (dev_idx + 1) % host.devices.len();
                    if tab == Tab::Fleet {
                        tab = Tab::Asic;
                    }
                    scroll = 0;
                }
            }
            Key::Char(b'[') | Key::Char(b'p') => {
                if !host.devices.is_empty() {
                    dev_idx = (dev_idx + host.devices.len() - 1) % host.devices.len();
                    if tab == Tab::Fleet {
                        tab = Tab::Asic;
                    }
                    scroll = 0;
                }
            }
            Key::Up | Key::Char(b'k') => {
                scroll = scroll.saturating_sub(1);
            }
            Key::Down | Key::Char(b'j') => {
                if scroll < max_scroll {
                    scroll += 1;
                }
            }
            Key::PageUp => {
                scroll = scroll.saturating_sub(view_rows.saturating_sub(2));
            }
            Key::PageDown | Key::Char(b' ') => {
                scroll = (scroll + view_rows.saturating_sub(2)).min(max_scroll);
            }
            Key::Home | Key::Char(b'g') => scroll = 0,
            Key::End | Key::Char(b'G') => scroll = max_scroll,
            Key::Char(b'r') => {
                host = collect_host_snapshot_with_cache(device_filter, Some(&cache));
                if dev_idx >= host.devices.len() {
                    dev_idx = 0;
                }
                last_refresh = Instant::now();
                status_msg = "Refreshed live telemetry (R = full re-attest).".into();
            }
            Key::Char(b'R') => {
                cache.clear();
                host = collect_host_snapshot_with_cache(device_filter, Some(&cache));
                if dev_idx >= host.devices.len() {
                    dev_idx = 0;
                }
                last_refresh = Instant::now();
                status_msg = "Full refresh + TPM re-attestation complete.".into();
            }
            Key::Char(b'a') | Key::Char(b'A') => {
                auto_refresh = !auto_refresh;
                last_refresh = Instant::now();
                status_msg = format!(
                    "Auto-refresh (2s): {}",
                    if auto_refresh { "ON" } else { "OFF" }
                );
            }
            _ => {}
        }
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn draw_frame(
    host: &HostSnapshot,
    dev_idx: usize,
    active_tab: Tab,
    body_lines: &[String],
    scroll: usize,
    view_rows: usize,
    cols: usize,
    auto_refresh: bool,
    status_msg: &str,
    color: bool,
) -> io::Result<()> {
    let p = Palette::new(color);
    let mut out = String::with_capacity(8192);
    // Home cursor + clear to end
    out.push_str("\x1b[H");

    // Fit the mark beside the existing header so it never costs a telemetry row.
    let width = cols - ASCII_LOGO[0].len();
    let logo = |out: &mut String, row: usize| {
        out.push_str(p.bcyan());
        out.push_str(ASCII_LOGO[row]);
        out.push_str(p.reset());
    };

    // Line 1: Titlebar
    logo(&mut out, 0);
    let auto_tag = if auto_refresh { "AUTO:2s" } else { "MANUAL" };
    let title = format!(
        " GAUDI2-Z v{}  |  Host: {}  |  Units: {}  |  {}  |  {}",
        env!("CARGO_PKG_VERSION"),
        host.hostname,
        host.devices.len(),
        auto_tag,
        host.timestamp_utc
    );
    if color {
        out.push_str("\x1b[1;37;44m");
    }
    out.push_str(&pad_or_trunc(&title, width));
    out.push_str(p.reset());
    out.push_str("\x1b[K\r\n");

    // Line 2: Multi-unit card strip
    logo(&mut out, 1);
    out.push_str(" Cards: ");
    let space = width - " Cards: ".len();
    let tags: Vec<_> = host.devices.iter()
        .map(|d| format!(" #{} {} ({}) ", d.index, d.card_name, d.pci_bdf))
        .collect();
    if host.devices.is_empty() {
        out.push_str("(none)");
    } else if tags.iter().map(|tag| tag.len() + 1).sum::<usize>() + 2 > space {
        let summary = match tags.get(dev_idx) {
            Some(tag) if active_tab != Tab::Fleet => format!("{}/{} {tag}", dev_idx + 1, tags.len()),
            _ => format!("{} units", tags.len()),
        };
        out.push_str(&pad_or_trunc(&summary, space));
    } else {
        for (i, tag) in tags.iter().enumerate() {
            if i == dev_idx && active_tab != Tab::Fleet {
                if color {
                    out.push_str("\x1b[1;30;46m");
                } else {
                    out.push('[');
                }
                out.push_str(tag);
                if color {
                    out.push_str(p.reset());
                } else {
                    out.push(']');
                }
            } else {
                out.push_str(p.dim());
                out.push_str(tag);
                out.push_str(p.reset());
            }
            out.push(' ');
        }
    }
    out.push_str("\x1b[K\r\n");

    // Line 3: CPU-Z Tab strip
    logo(&mut out, 2);
    let full_width = Tab::ALL.iter().map(|t| 4 + t.label().len()).sum::<usize>();
    let padding = if width >= full_width + Tab::ALL.len() { " " } else { "" };
    for &t in &Tab::ALL {
        let prefix = if !color && t == active_tab { '*' } else { ' ' };
        let label = if width >= full_width {
            format!("{prefix}[{}]{}{padding}", t.key(), t.label())
        } else if width >= 7 * Tab::ALL.len() {
            format!("{prefix}[{}]{:.3}", t.key(), t.label())
        } else if t == active_tab {
            format!("{prefix}[{}]{} ", t.key(), t.label())
        } else {
            continue;
        };
        if t == active_tab {
            if color {
                out.push_str("\x1b[1;37;44m");
            }
            out.push_str(&label);
            out.push_str(p.reset());
        } else {
            out.push_str(p.dim());
            out.push_str(&label);
            out.push_str(p.reset());
        }
    }
    out.push_str("\x1b[K\r\n");

    // Line 4: Separator
    out.push_str(p.cyan());
    out.push_str(&"─".repeat(cols.min(140)));
    out.push_str(p.reset());
    out.push_str("\x1b[K\r\n");

    // Viewport body
    for row in 0..view_rows {
        if let Some(line) = body_lines.get(scroll + row) {
            out.push_str(line);
        }
        out.push_str("\x1b[K\r\n");
    }

    // Bottom status + hotkey bar
    let pct = if body_lines.len() <= view_rows {
        "ALL".to_string()
    } else {
        format!("{}-{}/{}", scroll + 1, (scroll + view_rows).min(body_lines.len()), body_lines.len())
    };
    let footer = if status_msg.is_empty() {
        format!(
            " 0-9/←→:Tab  [/]:Card  ↑↓/PgUpDn:Scroll ({pct})  f:Feedback  r:Refresh  a:Auto  q:Quit"
        )
    } else {
        format!(" {status_msg}   ({pct})")
    };
    if color {
        out.push_str("\x1b[1;37;44m");
    }
    out.push_str(&pad_or_trunc(&footer, cols));
    out.push_str(p.reset());
    out.push_str("\x1b[K\x1b[J");

    let mut stdout = io::stdout();
    stdout.write_all(out.as_bytes())?;
    stdout.flush()
}

fn pad_or_trunc(s: &str, width: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() >= width {
        chars[..width].iter().collect()
    } else {
        let mut res = s.to_string();
        res.push_str(&" ".repeat(width - chars.len()));
        res
    }
}
