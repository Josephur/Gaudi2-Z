//! `gaudi2-z` — CPU-Z style CLI, interactive TUI, and built-in live Web UI
//! for Intel / Habana Gaudi 2 accelerators (single & multi-unit).

mod discover;
mod eeprom;
mod fdt;
mod feedback;
mod feedback_web;
mod json;
mod model;
mod render_html;
mod render_text;
mod sensors;
mod tui;
mod uapi;
mod web;

use std::env;
use std::fs;
use std::process::ExitCode;

use discover::{BootCache, collect_host_snapshot_with_cache};
use json::serialize_host_snapshot;
use render_html::render_cpuz_html;
use render_text::{Tab, render_full_report};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Mode {
    Auto,
    Plain,
    Tui,
    Json,
    Html(Option<String>),
    Web(String),
    Feedback,
}

struct CliOpts {
    mode: Mode,
    device_filter: Option<String>,
    tab: Option<Tab>,
    no_color: bool,
    help: bool,
    version: bool,
}

fn print_help() {
    println!(
        "gaudi2-z {} — CPU-Z style hardware, binning & telemetry inspector for Intel/Habana Gaudi 2\n\
         \n\
         USAGE:\n\
         \x20 gaudi2-z [OPTIONS]\n\
         \n\
         MODES (all in one binary):\n\
         \x20 (default)              Interactive CPU-Z TUI on a TTY, or full CLI report when piped\n\
         \x20 --tui                  Force interactive tabbed terminal UI\n\
         \x20 --plain, --all         Print full structured CPU-Z report to stdout\n\
         \x20 --tab <NAME|0-9>       Show one section: fleet, asic, binning, clocks, memory,\n\
         \x20                        sensors, eeprom, firmware, pcie, health\n\
         \x20 --json                 Output complete machine-readable JSON for all selected units\n\
         \x20 --html [FILE]          Write standalone CPU-Z HTML report (stdout if FILE omitted)\n\
         \x20 --feedback             Preview the optional hardware report for all cards (TTY only)\n\
         \x20                        Sharing is off by default. Confirm to send once via curl.\n\
         \x20 --web                  Launch built-in live CPU-Z web interface\n\
         \x20 --bind <HOST:PORT>     Web server bind address (default: 127.0.0.1:8085)\n\
         \n\
         SELECTION & DISPLAY:\n\
         \x20 -d, --device <SEL>     Filter by index (0, 1, ...), accel name (accel0), PCI BDF\n\
         \x20                        (0000:4c:00.0 or 4c:00.0), or 'all' (default: all)\n\
         \x20 --no-color             Disable ANSI colors in CLI/TUI output\n\
         \x20 -V, --version          Print version\n\
         \x20 -h, --help             Show this help\n\
         \n\
         EXAMPLES:\n\
         \x20 gaudi2-z --plain                 # Full CLI dump across all Gaudi units\n\
         \x20 gaudi2-z --tab binning           # Raw eFuse binning masks & die map\n\
         \x20 gaudi2-z --tui                   # Interactive tabbed CPU-Z terminal UI\n\
         \x20 gaudi2-z --web                   # Live web UI at http://127.0.0.1:8085/\n\
         \x20 gaudi2-z --web --bind 0.0.0.0:8085\n\
         \x20 gaudi2-z --html report.html      # Save offline single-file CPU-Z HTML snapshot\n\
         \x20 gaudi2-z -d 0 --json             # JSON telemetry for unit #0",
        env!("CARGO_PKG_VERSION")
    );
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<CliOpts, String> {
    let mut opts = CliOpts {
        mode: Mode::Auto,
        device_filter: None,
        tab: None,
        no_color: env::var_os("NO_COLOR").is_some(),
        help: false,
        version: false,
    };

    let mut bind_addr = "127.0.0.1:8085".to_string();
    let mut want_web = false;
    let mut want_feedback = false;
    let mut it = args.into_iter().peekable();
    let _prog = it.next();

    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => opts.help = true,
            "-V" | "--version" => opts.version = true,
            "--no-color" => opts.no_color = true,
            "--plain" | "--all" | "--cli" => opts.mode = Mode::Plain,
            "--tui" => opts.mode = Mode::Tui,
            "--json" => opts.mode = Mode::Json,
            "--web" => want_web = true,
            "--feedback" => want_feedback = true,
            "--bind" => {
                bind_addr = it
                    .next()
                    .ok_or_else(|| "--bind requires <HOST:PORT>".to_string())?;
            }
            "--html" => {
                let path = match it.peek() {
                    Some(next) if !next.starts_with('-') => it.next(),
                    _ => None,
                };
                opts.mode = Mode::Html(path);
            }
            "-d" | "--device" => {
                let val = it
                    .next()
                    .ok_or_else(|| "--device requires an index, accel name, or PCI BDF".to_string())?;
                opts.device_filter = Some(val);
            }
            "-t" | "--tab" => {
                let val = it
                    .next()
                    .ok_or_else(|| "--tab requires a tab name or number 0..9".to_string())?;
                let tab = Tab::from_name(&val).ok_or_else(|| {
                    format!(
                        "unknown tab '{val}' (expected: fleet, asic, binning, clocks, memory, sensors, eeprom, firmware, pcie, health, or 0..9)"
                    )
                })?;
                opts.tab = Some(tab);
            }
            other => return Err(format!("unrecognized argument: {other} (try --help)")),
        }
    }

    if want_feedback {
        if want_web || opts.mode != Mode::Auto || opts.tab.is_some() {
            return Err("--feedback must be used separately from other modes".into());
        }
        opts.mode = Mode::Feedback;
    }
    if want_web {
        opts.mode = Mode::Web(bind_addr);
    }

    Ok(opts)
}

fn main() -> ExitCode {
    let opts = match parse_args(env::args()) {
        Ok(o) => o,
        Err(msg) => {
            eprintln!("error: {msg}");
            return ExitCode::from(2);
        }
    };

    if opts.help {
        print_help();
        return ExitCode::SUCCESS;
    }
    if opts.version {
        println!("gaudi2-z {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    if let Mode::Web(bind_addr) = opts.mode {
        if let Err(e) = web::serve_web(&bind_addr, opts.device_filter) {
            eprintln!("error starting web server on {bind_addr}: {e}");
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }

    let cache = BootCache::new();
    let snapshot = collect_host_snapshot_with_cache(opts.device_filter.as_deref(), Some(&cache));
    let is_tty = tui::stdout_is_tty();
    let use_color = !opts.no_color && is_tty;

    match opts.mode {
        Mode::Feedback => {
            if let Err(msg) = tui::feedback_cli(&snapshot, opts.device_filter.as_deref()) {
                eprintln!("error: {msg}");
                return ExitCode::FAILURE;
            }
        }
        Mode::Json => {
            print!("{}", serialize_host_snapshot(&snapshot));
        }
        Mode::Html(path_opt) => {
            let html = render_cpuz_html(&snapshot, false);
            match path_opt {
                Some(path) => {
                    if let Err(e) = fs::write(&path, &html) {
                        eprintln!("error writing {path}: {e}");
                        return ExitCode::FAILURE;
                    }
                    eprintln!(
                        "Wrote CPU-Z HTML report ({} unit{}, {} bytes) to {path}",
                        snapshot.devices.len(),
                        if snapshot.devices.len() == 1 { "" } else { "s" },
                        html.len()
                    );
                }
                None => print!("{html}"),
            }
        }
        Mode::Tui => {
            if let Err(e) = tui::run_tui(
                snapshot,
                cache,
                opts.device_filter.as_deref(),
                opts.tab,
                !opts.no_color,
            ) {
                eprintln!("TUI error: {e}");
                return ExitCode::FAILURE;
            }
        }
        Mode::Plain => {
            print!("{}", render_full_report(&snapshot, opts.tab, use_color, is_tty));
        }
        Mode::Auto => {
            if is_tty && opts.tab.is_none() {
                if let Err(e) = tui::run_tui(
                    snapshot,
                    cache,
                    opts.device_filter.as_deref(),
                    None,
                    !opts.no_color,
                ) {
                    eprintln!("TUI error: {e}");
                    return ExitCode::FAILURE;
                }
            } else {
                print!("{}", render_full_report(&snapshot, opts.tab, use_color, is_tty));
            }
        }
        Mode::Web(_) => unreachable!(),
    }

    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_is_explicit_and_separate() {
        assert_eq!(
            parse_args(["gaudi2-z", "--feedback"].map(String::from)).unwrap().mode,
            Mode::Feedback
        );
        for flag in ["--json", "--plain", "--web", "--html", "--tui"] {
            assert!(parse_args(["gaudi2-z", "--feedback", flag].map(String::from)).is_err());
            assert!(parse_args(["gaudi2-z", flag, "--feedback"].map(String::from)).is_err());
        }
    }

    #[test]
    fn parses_cli_modes() {
        let o = parse_args(["gaudi2-z", "--web", "--bind", "0.0.0.0:9000", "-d", "0"].map(String::from))
            .unwrap();
        assert_eq!(o.mode, Mode::Web("0.0.0.0:9000".into()));
        assert_eq!(o.device_filter.as_deref(), Some("0"));

        let o2 = parse_args(["gaudi2-z", "--html", "out.html"].map(String::from)).unwrap();
        assert_eq!(o2.mode, Mode::Html(Some("out.html".into())));

        let o3 = parse_args(["gaudi2-z", "--tab", "binning", "--plain"].map(String::from)).unwrap();
        assert_eq!(o3.mode, Mode::Plain);
        assert_eq!(o3.tab, Some(Tab::Binning));
    }
}
