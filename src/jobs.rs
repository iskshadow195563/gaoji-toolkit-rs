use crate::adb::{AdbClient, PackageFilter};
use crate::model::{BatterySample, Device, DeviceOverview, DisplayState, SystemUiState};
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatchSummary {
    pub total: usize,
    pub success: usize,
    pub log: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UninstallLockInfo {
    pub num: u32,
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UninstallKind {
    ThirdParty,
    System,
    Missing,
}

#[derive(Clone, Debug)]
pub struct AppMeta {
    pub label: String,
    pub icon_png: Option<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Package,
    Display,
    Battery,
    Terminal,
    Other,
    SystemUi,
    NoLevel,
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
        bypass_low_sdk: bool,
    },
    InstallBatch {
        adb: String,
        serial: String,
        paths: Vec<String>,
        downgrade: bool,
        bypass_low_sdk: bool,
        log_path: String,
    },
    PushBatch {
        adb: String,
        serial: String,
        paths: Vec<String>,
        remote_dir: String,
        log_path: String,
    },
    GoogleBatch {
        adb: String,
        serial: String,
        packages: Vec<String>,
        enable: bool,
    },
    PackageInfo {
        adb: String,
        serial: String,
        pkg: String,
    },
    UninstallLockQuery {
        adb: String,
        serial: String,
        pkg: String,
    },
    UninstallLockSet {
        adb: String,
        serial: String,
        pkg: String,
        num: u32,
        allow: bool,
    },
    UninstallProbe {
        adb: String,
        serial: String,
        pkg: String,
    },
    SmartUninstall {
        adb: String,
        serial: String,
        pkg: String,
        kind: UninstallKind,
    },
    Foreground {
        adb: String,
        serial: String,
    },
    PowerdumperEnable {
        adb: String,
        serial: String,
    },
    AppMetadata {
        adb: String,
        serial: String,
        pkg: String,
        cache_dir: String,
    },
    Wireless {
        adb: String,
        serial: String,
        connect: bool,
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
    PhoneScreenshot {
        adb: String,
        serial: String,
        filename: String,
        push_to_pc: bool,
        delete_after: bool,
        dest_dir: String,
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
    InstallBatch {
        serial: String,
        result: Result<BatchSummary, String>,
    },
    PushBatch {
        serial: String,
        result: Result<BatchSummary, String>,
    },
    GoogleBatch {
        serial: String,
        enable: bool,
        result: Result<usize, String>,
    },
    PackageInfo {
        serial: String,
        pkg: String,
        result: Result<String, String>,
    },
    UninstallLockQuery {
        serial: String,
        pkg: String,
        result: Result<UninstallLockInfo, String>,
    },
    UninstallLockSet {
        serial: String,
        result: Result<String, String>,
    },
    UninstallProbe {
        serial: String,
        pkg: String,
        result: Result<UninstallKind, String>,
    },
    SmartUninstall {
        serial: String,
        pkg: String,
        kind: UninstallKind,
        result: Result<String, String>,
    },
    Foreground {
        serial: String,
        result: Result<(String, String), String>,
    },
    PowerdumperEnable {
        serial: String,
        result: Result<(), String>,
    },
    AppMetadata {
        serial: String,
        pkg: String,
        result: Result<AppMeta, String>,
    },
    Wireless {
        serial: String,
        connect: bool,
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
    PhoneScreenshot {
        serial: String,
        result: Result<String, String>,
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
            ActionKind::NoLevel => "action_nolevel",
        },
        Job::Install { .. } => "install",
        Job::InstallBatch { .. } => "install_batch",
        Job::PushBatch { .. } => "push_batch",
        Job::GoogleBatch { .. } => "google_batch",
        Job::PackageInfo { .. } => "package_info",
        Job::UninstallLockQuery { .. } => "uninstall_lock_query",
        Job::UninstallLockSet { .. } => "uninstall_lock_set",
        Job::UninstallProbe { .. } => "uninstall_probe",
        Job::SmartUninstall { .. } => "smart_uninstall",
        Job::Foreground { .. } => "foreground",
        Job::PowerdumperEnable { .. } => "powerdumper_enable",
        Job::AppMetadata { .. } => "app_metadata",
        Job::Wireless { .. } => "wireless",
        Job::AdbCommand { .. } => "terminal",
        Job::ExtractApk { .. } => "extract",
        Job::Screenshot { .. } => "screenshot",
        Job::PhoneScreenshot { .. } => "phone_screenshot",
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

fn reset_batch_log(path: &str) -> Result<(), String> {
    if let Some(parent) = Path::new(path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("無法建立 Log 目錄（{}）：{e}", parent.display()))?;
        }
    }
    std::fs::write(path, b"").map_err(|e| format!("無法寫入 Log 檔（{path}）：{e}"))
}

fn append_batch_log(path: &str, text: &str) -> Result<(), String> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("無法寫入 Log 檔（{path}）：{e}"))?;
    file.write_all(text.as_bytes())
        .map_err(|e| format!("無法寫入 Log 檔（{path}）：{e}"))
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
        Job::Install {
            adb,
            serial,
            path,
            downgrade,
            bypass_low_sdk,
        } => {
            let result = AdbClient::new(adb)
                .install_apk(&serial, &path, downgrade, bypass_low_sdk)
                .await;
            Event::Install { serial, result }
        }
        Job::InstallBatch {
            adb,
            serial,
            paths,
            downgrade,
            bypass_low_sdk,
            log_path,
        } => {
            let result = async {
                reset_batch_log(&log_path)?;
                let client = AdbClient::new(adb);
                let total = paths.len();
                let mut success = 0usize;
                let mut log = String::new();
                for path in paths {
                    if let Err(e) = client
                        .install_apk(&serial, &path, downgrade, bypass_low_sdk)
                        .await
                    {
                        let line = format!("{path}: {e}\r\n");
                        append_batch_log(&log_path, &line)?;
                        log.push_str(&line);
                    } else {
                        success += 1;
                    }
                }
                Ok(BatchSummary { total, success, log })
            }
            .await;
            Event::InstallBatch { serial, result }
        }
        Job::PushBatch {
            adb,
            serial,
            paths,
            remote_dir,
            log_path,
        } => {
            let result = async {
                reset_batch_log(&log_path)?;
                let client = AdbClient::new(adb);
                let total = paths.len();
                let mut success = 0usize;
                let mut log = String::new();
                for path in paths {
                    let file_name = Path::new(&path)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.clone());
                    let remote = format!("{remote_dir}{file_name}");
                    if let Err(e) = client.push_file(&serial, &path, &remote).await {
                        let line = format!("{path}: {e}\r\n");
                        append_batch_log(&log_path, &line)?;
                        log.push_str(&line);
                    } else {
                        success += 1;
                    }
                }
                Ok(BatchSummary { total, success, log })
            }
            .await;
            Event::PushBatch { serial, result }
        }
        Job::GoogleBatch {
            adb,
            serial,
            packages,
            enable,
        } => {
            let result = async {
                let client = AdbClient::new(adb);
                let mut success = 0usize;
                for pkg in packages {
                    let cmd = if enable {
                        format!("pm enable {pkg}")
                    } else {
                        format!("pm disable-user {pkg}")
                    };
                    if client.shell_action(&serial, &cmd).await.is_ok() {
                        success += 1;
                    }
                }
                Ok(success)
            }
            .await;
            Event::GoogleBatch {
                serial,
                enable,
                result,
            }
        }
        Job::PackageInfo { adb, serial, pkg } => {
            let result = AdbClient::new(adb).package_info(&serial, &pkg).await;
            Event::PackageInfo {
                serial,
                pkg,
                result,
            }
        }
        Job::UninstallLockQuery { adb, serial, pkg } => {
            let result = async {
                let client = AdbClient::new(adb);
                let third = client.shell(&serial, "pm list package -3", 20).await?;
                if !third.contains(&pkg) {
                    return Err("本功能仅适用于第三方软件！".to_string());
                }
                let sdk_text = client
                    .shell(&serial, "getprop ro.build.version.sdk", 15)
                    .await?;
                let sdk = sdk_text
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| format!("无法解析 Android SDK：{}", sdk_text.trim()))?;
                if sdk < 25 {
                    return Err("本功能不支持安卓7.1.2以下的系统".to_string());
                }
                if sdk > 35 {
                    return Err("本功能不支持安卓15以上的系统".to_string());
                }
                let num = crate::original_ops::uninstall_lock_code(sdk)
                    .ok_or_else(|| format!("当前 Android SDK {sdk} 不支援卸载锁"))?;
                let query = crate::original_ops::uninstall_lock_query_command(num, &pkg);
                let out = client.shell(&serial, &query, 20).await?;
                Ok(UninstallLockInfo {
                    num,
                    locked: out.contains('1'),
                })
            }
            .await;
            Event::UninstallLockQuery {
                serial,
                pkg,
                result,
            }
        }
        Job::UninstallLockSet {
            adb,
            serial,
            pkg,
            num,
            allow,
        } => {
            let result = async {
                let client = AdbClient::new(adb);
                if allow {
                    let cmd = crate::original_ops::uninstall_lock_set_command(num, &pkg, false);
                    client.shell(&serial, &cmd, 20).await?;
                    Ok(format!("已允许卸载 {pkg}"))
                } else {
                    let cmd = crate::original_ops::uninstall_lock_set_command(num, &pkg, true);
                    client.shell(&serial, &cmd, 20).await?;
                    let query = crate::original_ops::uninstall_lock_query_command(num, &pkg);
                    let out = client.shell(&serial, &query, 20).await?;
                    if out.contains('1') {
                        Ok(format!("已禁止卸载 {pkg}"))
                    } else {
                        Ok(format!("当前系统不允许此操作，本功能不可用！{pkg}"))
                    }
                }
            }
            .await;
            Event::UninstallLockSet { serial, result }
        }
        Job::UninstallProbe { adb, serial, pkg } => {
            let result = async {
                let client = AdbClient::new(adb);
                let third = client.shell(&serial, "pm list package -3", 20).await?;
                if third.contains(&pkg) {
                    return Ok(UninstallKind::ThirdParty);
                }
                let system = client.shell(&serial, "pm list package -s", 20).await?;
                if system.contains(&pkg) {
                    Ok(UninstallKind::System)
                } else {
                    Ok(UninstallKind::Missing)
                }
            }
            .await;
            Event::UninstallProbe {
                serial,
                pkg,
                result,
            }
        }
        Job::SmartUninstall {
            adb,
            serial,
            pkg,
            kind,
        } => {
            let result = async {
                let client = AdbClient::new(adb);
                match kind {
                    UninstallKind::ThirdParty => {
                        let out = client
                            .run(&["-s", &serial, "uninstall", &pkg], 120)
                            .await?;
                        let text = format!("{}{}", out.stdout, out.stderr);
                        if out.ok && out.stdout.contains("Success") {
                            Ok(format!("已卸载 {pkg}"))
                        } else {
                            Err(text.trim().to_string())
                        }
                    }
                    UninstallKind::System => {
                        let out = client
                            .shell_action(
                                &serial,
                                &format!("pm uninstall -k --user 0 {pkg}"),
                            )
                            .await?;
                        if out.contains("Success") {
                            Ok(format!("已卸载系统软件 {pkg}"))
                        } else {
                            Err(format!("卸载 {pkg} 失败。厂商不允许卸载该软件！"))
                        }
                    }
                    UninstallKind::Missing => Err(format!("{pkg} 不存在！")),
                }
            }
            .await;
            Event::SmartUninstall {
                serial,
                pkg,
                kind,
                result,
            }
        }
        Job::Foreground { adb, serial } => {
            let result = AdbClient::new(adb).foreground_package(&serial).await;
            Event::Foreground { serial, result }
        }
        Job::PowerdumperEnable { adb, serial } => {
            let result = async {
                let client = AdbClient::new(adb);
                let path = client
                    .shell(&serial, "pm path com.jamcz.powerdumper", 15)
                    .await?;
                if !path.contains("package:") {
                    return Err("APP_MISSING".to_string());
                }
                client
                    .shell_action(&serial, "am force-stop com.jamcz.powerdumper")
                    .await?;
                // Original starts the activity without -s (default device).
                let out = client
                    .run(
                        &[
                            "shell",
                            "am start -n com.jamcz.powerdumper/.MainActivity",
                        ],
                        20,
                    )
                    .await?;
                let text = format!("{}{}", out.stdout, out.stderr);
                if out.ok {
                    Ok(())
                } else {
                    Err(text.trim().to_string())
                }
            }
            .await;
            Event::PowerdumperEnable { serial, result }
        }
        Job::AppMetadata {
            adb,
            serial,
            pkg,
            cache_dir,
        } => {
            let result = async {
                if pkg.is_empty()
                    || pkg.len() > 200
                    || !pkg
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
                {
                    return Err("套件名稱不合法".to_string());
                }
                let client = AdbClient::new(adb);
                let pm = client
                    .shell(&serial, &format!("pm path {pkg}"), 20)
                    .await?;
                let remote = pm
                    .lines()
                    .find_map(|l| l.trim().strip_prefix("package:"))
                    .map(|s| s.trim().to_string())
                    .ok_or_else(|| format!("找不到 {pkg} 的 APK 路徑"))?;
                if !remote.starts_with('/') || remote.contains('\n') {
                    return Err(format!("裝置回傳的 APK 路徑不合法：{remote}"));
                }
                let dir = Path::new(&cache_dir).join("appmeta");
                std::fs::create_dir_all(&dir)
                    .map_err(|e| format!("無法建立暫存目錄：{e}"))?;
                let path = dir.join(format!("{pkg}.apk"));
                let path_text = path.display().to_string();
                let out = client
                    .run(
                        &["-s", &serial, "pull", remote.as_str(), path_text.as_str()],
                        240,
                    )
                    .await?;
                if !out.ok {
                    let _ = std::fs::remove_file(&path);
                    return Err(format!("{}{}", out.stdout, out.stderr).trim().to_string());
                }
                let parsed = (|| -> Result<AppMeta, String> {
                    let apk = apk_info::Apk::new(&path).map_err(|e| e.to_string())?;
                    let label = apk
                        .get_application_label()
                        .filter(|v| !v.trim().is_empty())
                        .unwrap_or_else(|| pkg.clone());
                    let icon_png = apk.get_application_icon().and_then(|icon| {
                        let lower = icon.to_lowercase();
                        if lower.ends_with(".png") || lower.ends_with(".webp") {
                            apk.read(&icon).ok().map(|(bytes, _)| bytes)
                        } else {
                            None
                        }
                    });
                    Ok(AppMeta { label, icon_png })
                })();
                let _ = std::fs::remove_file(&path);
                parsed
            }
            .await;
            Event::AppMetadata {
                serial,
                pkg,
                result,
            }
        }
        Job::Wireless {
            adb,
            serial,
            connect,
        } => {
            let client = AdbClient::new(adb);
            let result = if connect {
                client.wireless_enable(&serial).await
            } else {
                client.wireless_disable(&serial).await
            };
            Event::Wireless {
                serial,
                connect,
                result,
            }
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
            let client = AdbClient::new(adb);
            let version = client
                .version_name(&serial, &pkg)
                .await
                .map(|v| safe_filename_part(&v))
                .unwrap_or_default();
            let file_name = if version.is_empty() {
                format!("{pkg}.apk")
            } else {
                format!("{pkg}_{version}.apk")
            };
            let dest = Path::new(&dest_dir).join(file_name).display().to_string();
            let result = client.extract_apk(&serial, &pkg, &dest).await;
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
        Job::PhoneScreenshot {
            adb,
            serial,
            filename,
            push_to_pc,
            delete_after,
            dest_dir,
        } => {
            let result = async {
                let client = AdbClient::new(adb);
                let remote = format!("/sdcard/{filename}");
                client
                    .shell_action(
                        &serial,
                        &format!("/system/bin/screencap -p {remote}"),
                    )
                    .await?;
                let mut message = format!("已保存 {filename} 在手机存储");
                if push_to_pc {
                    std::fs::create_dir_all(&dest_dir)
                        .map_err(|e| format!("無法建立 Screenshots 目錄：{e}"))?;
                    let out = client
                        .run(&["-s", &serial, "pull", &remote, &dest_dir], 120)
                        .await?;
                    if !out.ok {
                        return Err(format!("{}{}", out.stdout, out.stderr).trim().to_string());
                    }
                    message = format!("已推送 {filename} 到Screenshots目录");
                }
                if delete_after {
                    client
                        .shell_action(&serial, &format!("rm {remote}"))
                        .await?;
                }
                Ok(message)
            }
            .await;
            Event::PhoneScreenshot { serial, result }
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

fn safe_filename_part(text: &str) -> String {
    let mut out = String::new();
    for ch in text.trim().chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    out.trim_matches('.').trim().to_string()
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
