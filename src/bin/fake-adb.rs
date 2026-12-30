//! Test double for adb.exe. It is built as a separate binary so integration
//! tests can exercise the real AdbClient / Job code paths without a phone.
//! Each test copies this exe into its own temp dir with a `fake_adb.json`
//! sidecar: { log, rules: [{contains, stdout, stdout_file, stderr, exit,
//! delay_ms, marker_after_delay}], default: {...} }.

use serde::Deserialize;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::process::exit;
use std::time::Duration;

#[derive(Deserialize, Default, Clone)]
struct Rule {
    contains: Option<String>,
    stdout: Option<String>,
    stdout_file: Option<String>,
    stderr: Option<String>,
    exit: Option<i32>,
    delay_ms: Option<u64>,
    marker_after_delay: Option<String>,
    /// Test helper for `adb pull`: copy this host file to the last argv path.
    copy_to_last_from: Option<String>,
}

#[derive(Deserialize, Default)]
struct Config {
    log: Option<String>,
    #[serde(default)]
    rules: Vec<Rule>,
    default: Option<Rule>,
}

fn main() {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_default();
    let cfg_path = exe_dir.join("fake_adb.json");
    let cfg: Config = fs::read_to_string(&cfg_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let joined = args.join(" ");

    if let Some(log) = &cfg.log {
        if let Some(parent) = Path::new(log).parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(f, "{joined}");
        }
    }

    let rule = cfg
        .rules
        .iter()
        .find(|r| r.contains.as_deref().map(|c| joined.contains(c)).unwrap_or(false))
        .or(cfg.default.as_ref());

    if let Some(r) = rule {
        if let Some(ms) = r.delay_ms {
            if ms > 0 {
                std::thread::sleep(Duration::from_millis(ms));
            }
        }
        if let Some(marker) = &r.marker_after_delay {
            let _ = fs::write(marker, b"done");
        }
        if let Some(src) = &r.copy_to_last_from {
            if let Some(dest) = args.last() {
                if let Some(parent) = Path::new(dest).parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::copy(src, dest);
            }
        }
        if let Some(out) = &r.stdout {
            let _ = io::stdout().write_all(out.as_bytes());
            let _ = io::stdout().flush();
        }
        if let Some(file) = &r.stdout_file {
            if let Ok(bytes) = fs::read(file) {
                let _ = io::stdout().write_all(&bytes);
                let _ = io::stdout().flush();
            }
        }
        if let Some(err) = &r.stderr {
            let _ = io::stderr().write_all(err.as_bytes());
            let _ = io::stderr().flush();
        }
        if let Some(code) = r.exit {
            exit(code);
        }
    }
}
