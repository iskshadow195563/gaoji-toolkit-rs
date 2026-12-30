use crate::adb::{AdbClient, PackageFilter};
use crate::model::{BatterySample, Device, DeviceOverview, DisplayState, SystemUiState};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Package,
    Display,
    Battery,
    Terminal,
    Other,
    SystemUi,
}

#[derive(Clone, Debug)]
pub enum Job {
    Devices {
        adb: String,
    },
    Overview {
        adb: String,
        serial: String,
    },
    Cpu {
        adb: String,
        serial: String,
    },
    CpuTable {
        adb: String,
        serial: String,
        core: u32,
    },
    Display {
        adb: String,
        serial: String,
    },
    SystemUi {
        adb: String,
        serial: String,
    },
    BatterySample {
        adb: String,
        serial: String,
        record_power: bool,
    },
    Packages {
        adb: String,
        serial: String,
        filter: PackageFilter,
    },
    Shell {
        adb: String,
        serial: String,
        cmd: String,
        kind: ActionKind,
        label: String,
    },
    Install {
        adb: String,
        serial: String,
        path: String,
        downgrade: bool,
    },
    AdbCommand {
        adb: String,
        serial: String,
        args: Vec<String>,
        label: String,
    },
    ExtractApk {
        adb: String,
        serial: String,
        pkg: String,
        dest_dir: String,
    },
    Screenshot {
        adb: String,
        serial: String,
        dest: String,
    },
    Reboot {
        adb: String,
        serial: String,
        mode: String,
    },
    Script {
        adb: String,
        serial: String,
        script: String,
        delay_ms: u64,
    },
}

#[derive(Debug)]
pub enum Event {
    Devices(Result<Vec<Device>, String>),
    Overview {
        serial: String,
        result: Result<DeviceOverview, String>,
    },
    Cpu {
        serial: String,
        result: Result<Vec<u32>, String>,
    },
    CpuTable {
        serial: String,
        core: u32,
        result: Result<Vec<u32>, String>,
    },
    Display {
        serial: String,
        result: Result<DisplayState, String>,
    },
    SystemUi {
        serial: String,
        result: Result<SystemUiState, String>,
    },
    BatterySample {
        serial: String,
        result: Result<BatterySample, String>,
    },
    Packages {
        serial: String,
        filter: PackageFilter,
        result: Result<Vec<String>, String>,
    },
    Action {
        serial: String,
        kind: ActionKind,
        label: String,
        result: Result<String, String>,
    },
    Install {
        serial: String,
        result: Result<String, String>,
    },
    ExtractApk {
        serial: String,
        pkg: String,
        dest: String,
        result: Result<String, String>,
    },
    Screenshot {
        serial: String,
        dest: String,
        result: Result<(u32, u32, Vec<u8>), String>,
    },
    Reboot {
        serial: String,
        result: Result<String, String>,
    },
    Script {
        serial: String,
        result: Result<String, String>,
    },
}

/// A request envelope carries a monotonically increasing id and a "topic".
/// The UI only accepts the newest response per topic, and drops all device
/// topics when the selected device changes. This prevents stale async work
/// from device A mutating the state shown for device B.
#[derive(Clone, Debug)]
pub struct Request {
    pub id: u64,
    pub topic: &'static str,
    pub job: Job,
}

#[derive(Debug)]
pub struct Response {
    pub id: u64,
    pub topic: &'static str,
    pub event: Event,
}

pub fn job_topic(job: &Job) -> &'static str {
    match job {
        Job::Devices { .. } => "devices",
        Job::Overview { .. } => "overview",
        Job::Cpu { .. } => "cpu",
        Job::CpuTable { .. } => "cpu_table",
        Job::Display { .. } => "display",
        Job::SystemUi { .. } => "sysui",
        Job::BatterySample { .. } => "battery_sample",
        Job::Packages { .. } => "packages",
        Job::Shell { kind, .. } => match kind {
            ActionKind::Package => "action_package",
            ActionKind::Display => "action_display",
            ActionKind::Battery => "action_battery",
            ActionKind::Terminal => "terminal",
            ActionKind::Other => "action_other",
            ActionKind::SystemUi => "action_sysui",
        },
        Job::Install { .. } => "install",
        Job::AdbCommand { .. } => "terminal",
        Job::ExtractApk { .. } => "extract",
        Job::Screenshot { .. } => "screenshot",
        Job::Reboot { .. } => "reboot",
        Job::Script { .. } => "script",
    }
}

#[derive(Default)]
pub struct RequestTracker {
    next_id: u64,
    latest: HashMap<&'static str, u64>,
}

impl RequestTracker {
    pub fn issue(&mut self, topic: &'static str) -> u64 {
        self.next_id = self.next_id.wrapping_add(1);
        if self.next_id == 0 {
            self.next_id = 1;
        }
        self.latest.insert(topic, self.next_id);
        self.next_id
    }

    pub fn accept(&self, topic: &'static str, id: u64) -> bool {
        self.latest.get(topic).copied() == Some(id)
    }

    /// Drop every in-flight device-specific topic, but keep the global
    /// device-list request (its serial is not tied to the old selection).
    pub fn invalidate_device_topics(&mut self) {
        self.latest.retain(|k, _| *k == "devices");
    }

    /// Drop every topic, including an in-flight device-list request. Used when
    /// the adb path becomes invalid/changes so an old adb's device list can
    /// never repopulate the UI after the state was cleared.
    pub fn invalidate_all(&mut self) {
        self.latest.clear();
    }
}

pub async fn run_request(req: Request) -> Response {
    let event = run_job(req.job).await;
    Response {
        id: req.id,
        topic: req.topic,
        event,
    }
}

pub async fn run_job(job: Job) -> Event {
    match job {
        Job::Devices { adb } => Event::Devices(AdbClient::new(adb).devices().await),
        Job::Overview { adb, serial } => {
            let result = AdbClient::new(adb).overview(&serial).await;
            Event::Overview { serial, result }
        }
        Job::Cpu { adb, serial } => {
            let result = AdbClient::new(adb).cpu_frequencies(&serial).await;
            Event::Cpu { serial, result }
        }
        Job::CpuTable { adb, serial, core } => {
            let result = AdbClient::new(adb).cpu_frequency_table(&serial, core).await;
            Event::CpuTable { serial, core, result }
        }
        Job::Display { adb, serial } => {
            let result = AdbClient::new(adb).display_state(&serial).await;
            Event::Display { serial, result }
        }
        Job::SystemUi { adb, serial } => {
            let result = AdbClient::new(adb).system_ui(&serial).await;
            Event::SystemUi { serial, result }
        }
        Job::BatterySample { adb, serial, record_power } => {
            let result = AdbClient::new(adb).battery_sample(&serial, record_power).await;
            Event::BatterySample { serial, result }
        }
        Job::Packages { adb, serial, filter } => {
            let result = AdbClient::new(adb).packages(&serial, filter).await;
            Event::Packages {
                serial,
                filter,
                result,
            }
        }
        Job::Shell {
            adb,
            serial,
            cmd,
            kind,
            label,
        } => {
            let result = AdbClient::new(adb).shell_action(&serial, &cmd).await;
            Event::Action {
                serial,
                kind,
                label,
                result,
            }
        }
        Job::Install { adb, serial, path, downgrade } => {
            let result = AdbClient::new(adb).install_apk(&serial, &path, downgrade).await;
            Event::Install { serial, result }
        }
        Job::AdbCommand { adb, serial, args, label } => {
            let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
            let result = match AdbClient::new(adb).run(&refs, 120).await {
                Ok(out) => {
                    let text = format!("{}{}", out.stdout, out.stderr);
                    if out.ok { Ok(text.trim().to_string()) } else { Err(text.trim().to_string()) }
                }
                Err(e) => Err(e),
            };
            Event::Action { serial, kind: ActionKind::Terminal, label, result }
        }
        Job::ExtractApk {
            adb,
            serial,
            pkg,
            dest_dir,
        } => {
            let dest = Path::new(&dest_dir)
                .join(format!("{pkg}.apk"))
                .display()
                .to_string();
            let result = AdbClient::new(adb).extract_apk(&serial, &pkg, &dest).await;
            Event::ExtractApk {
                serial,
                pkg,
                dest,
                result,
            }
        }
        Job::Screenshot { adb, serial, dest } => {
            let result = async {
                let bytes = AdbClient::new(adb).screenshot_png(&serial).await?;
                if let Some(parent) = Path::new(&dest).parent() {
                    if !parent.as_os_str().is_empty() {
                        std::fs::create_dir_all(parent).map_err(|e| format!("無法建立目錄：{e}"))?;
                    }
                }
                std::fs::write(&dest, &bytes).map_err(|e| format!("無法寫入檔案：{e}"))?;
                let img = image::load_from_memory(&bytes).map_err(|e| format!("PNG 解碼失敗：{e}"))?;
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                Ok((w, h, rgba.into_raw()))
            }
            .await;
            Event::Screenshot { serial, dest, result }
        }
        Job::Reboot { adb, serial, mode } => {
            let result = AdbClient::new(adb).reboot(&serial, &mode).await;
            Event::Reboot { serial, result }
        }
        Job::Script {
            adb,
            serial,
            script,
            delay_ms,
        } => {
            let result = async {
                let client = AdbClient::new(adb);
                let mut log = String::new();
                let mut count = 0usize;
                for raw in script.lines() {
                    let cmd = raw.trim();
                    if cmd.is_empty() || cmd.starts_with('#') {
                        continue;
                    }
                    count += 1;
                    log.push_str(&format!("$ {cmd}\n"));
                    match client.shell_action(&serial, cmd).await {
                        Ok(out) => {
                            let out = out.trim_end();
                            if !out.is_empty() {
                                log.push_str(out);
                                log.push('\n');
                            }
                        }
                        Err(e) => {
                            log.push_str(&format!("[錯誤] {e}\n"));
                            return Err(log);
                        }
                    }
                    if delay_ms > 0 {
                        tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                    }
                }
                if count == 0 {
                    Err("腳本沒有任何可執行指令".to_string())
                } else {
                    Ok(log)
                }
            }
            .await;
            Event::Script { serial, result }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_tracker_accepts_only_latest_and_drops_device_topics() {
        let mut tracker = RequestTracker::default();
        let old_overview = tracker.issue("overview");
        let new_overview = tracker.issue("overview");
        assert!(!tracker.accept("overview", old_overview));
        assert!(tracker.accept("overview", new_overview));

        let devices = tracker.issue("devices");
        let screenshot = tracker.issue("screenshot");
        tracker.invalidate_device_topics();
        assert!(!tracker.accept("screenshot", screenshot));
        assert!(!tracker.accept("overview", new_overview));
        assert!(tracker.accept("devices", devices));

        let screenshot2 = tracker.issue("screenshot");
        tracker.invalidate_all();
        assert!(!tracker.accept("screenshot", screenshot2));
        assert!(!tracker.accept("devices", devices));
    }
}
