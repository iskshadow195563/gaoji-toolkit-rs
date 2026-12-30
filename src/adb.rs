use crate::model::*;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

#[derive(Clone, Debug)]
pub struct RawOutput {
    pub ok: bool,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Clone, Debug)]
pub struct BytesOutput {
    pub ok: bool,
    pub bytes: Vec<u8>,
    pub stderr: String,
}

#[derive(Clone, Debug)]
pub struct AdbClient {
    pub path: String,
}

fn build_command(adb_path: &str, args: &[&str]) -> Command {
    let mut cmd = Command::new(adb_path);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW: never flash a console window when invoked from a GUI app.
        // We still execute the real adb.exe directly; cmd.exe is NOT involved.
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

fn clean(s: &str) -> String {
    s.trim_end_matches(['\r', '\n']).to_string()
}

fn failure_text(out: &RawOutput) -> String {
    let e = out.stderr.trim();
    if !e.is_empty() {
        e.to_string()
    } else {
        let o = out.stdout.trim();
        if !o.is_empty() {
            o.to_string()
        } else {
            format!("adb 退出碼 {:?}", out.code)
        }
    }
}

impl AdbClient {
    pub fn new(path: impl Into<String>) -> Self {
        Self { path: path.into() }
    }

    pub async fn run(&self, args: &[&str], timeout_secs: u64) -> Result<RawOutput, String> {
        let mut cmd = build_command(&self.path, args);
        let fut = cmd.output();
        match tokio::time::timeout(Duration::from_secs(timeout_secs), fut).await {
            Ok(Ok(o)) => Ok(RawOutput {
                ok: o.status.success(),
                code: o.status.code(),
                stdout: String::from_utf8_lossy(&o.stdout).to_string(),
                stderr: String::from_utf8_lossy(&o.stderr).to_string(),
            }),
            Ok(Err(e)) => Err(format!("無法執行 adb（{}）：{e}", self.path)),
            Err(_) => Err(format!("adb 命令逾時（>{timeout_secs}s）")),
        }
    }

    pub async fn run_bytes(&self, args: &[&str], timeout_secs: u64) -> Result<BytesOutput, String> {
        let mut cmd = build_command(&self.path, args);
        let fut = cmd.output();
        match tokio::time::timeout(Duration::from_secs(timeout_secs), fut).await {
            Ok(Ok(o)) => Ok(BytesOutput {
                ok: o.status.success(),
                bytes: o.stdout,
                stderr: String::from_utf8_lossy(&o.stderr).to_string(),
            }),
            Ok(Err(e)) => Err(format!("無法執行 adb（{}）：{e}", self.path)),
            Err(_) => Err(format!("adb 命令逾時（>{timeout_secs}s）")),
        }
    }

    pub async fn shell(&self, serial: &str, cmd: &str, timeout_secs: u64) -> Result<String, String> {
        let args = ["-s", serial, "shell", cmd];
        let out = self.run(&args, timeout_secs).await?;
        if out.ok {
            Ok(clean(&out.stdout))
        } else {
            Err(failure_text(&out))
        }
    }

    pub async fn devices(&self) -> Result<Vec<Device>, String> {
        let out = self.run(&["devices", "-l"], 10).await?;
        if !out.ok {
            return Err(failure_text(&out));
        }
        Ok(parse_devices(&out.stdout))
    }

    /// Fetch the whole overview with 4 direct adb.exe processes running concurrently.
    /// No cmd.exe wrapper, no shared adb shell session, no UI-thread blocking.
    pub async fn overview(&self, serial: &str) -> Result<DeviceOverview, String> {
        let (props, size, density, battery) = tokio::try_join!(
            self.shell(serial, "getprop", 20),
            self.shell(serial, "wm size", 15),
            self.shell(serial, "wm density", 15),
            self.shell(serial, "dumpsys battery", 20),
        )?;
        let props = parse_getprop(&props);
        let battery = parse_battery(&battery);
        let (board, kernel, uptime, blocks) = tokio::join!(
            self.shell(serial, "cat /sys/devices/soc0/serial_number", 10),
            self.shell(serial, "uname -r", 10),
            self.shell(serial, "cat /proc/uptime", 10),
            self.shell(serial, "ls /dev/block", 10),
        );
        let mut overview = build_overview(&props, &size, &density, battery, serial);
        overview.board_id = board.unwrap_or_default().trim().to_string();
        overview.kernel = kernel.unwrap_or_default().trim().to_string();
        let uptime_text = uptime.unwrap_or_default();
        overview.uptime_secs = parse_uptime_seconds(&uptime_text);
        let blocks_text = blocks.unwrap_or_default();
        overview.flash_type = if blocks_text.trim().is_empty() {
            String::new()
        } else {
            flash_type_from_blocks(&blocks_text).to_string()
        };
        Ok(overview)
    }

    pub async fn display_state(&self, serial: &str) -> Result<DisplayState, String> {
        let (size, density, font, win, trans, anim, timeout) = tokio::try_join!(
            self.shell(serial, "wm size", 15),
            self.shell(serial, "wm density", 15),
            self.shell(serial, "settings get system font_scale", 15),
            self.shell(serial, "settings get global window_animation_scale", 15),
            self.shell(serial, "settings get global transition_animation_scale", 15),
            self.shell(serial, "settings get global animator_duration_scale", 15),
            self.shell(serial, "settings get system screen_off_timeout", 15),
        )?;
        Ok(DisplayState {
            wm_size: parse_display_size(&size),
            wm_density: parse_density(&density),
            font_scale: parse_float(&font).unwrap_or(1.0),
            window_scale: parse_float(&win).unwrap_or(1.0),
            transition_scale: parse_float(&trans).unwrap_or(1.0),
            animator_scale: parse_float(&anim).unwrap_or(1.0),
            screen_timeout_ms: parse_timeout_ms(&timeout),
        })
    }

    pub async fn system_ui(&self, serial: &str) -> Result<SystemUiState, String> {
        let norm = |s: String| {
            let t = s.trim().to_string();
            if t == "null" { String::new() } else { t }
        };
        let (icons, clock, rot, policy) = tokio::try_join!(
            self.shell(serial, "settings get secure icon_blacklist", 15),
            self.shell(serial, "settings get secure clock_seconds", 15),
            self.shell(serial, "settings get secure show_rotation_suggestions", 15),
            self.shell(serial, "settings get global policy_control", 15),
        )?;
        Ok(SystemUiState {
            icon_blacklist: norm(icons),
            clock_seconds: clock.trim() == "1",
            hide_rotation_suggestions: rot.trim() == "0",
            policy_control: norm(policy),
        })
    }

    /// One sample for the auto battery statistics feature.
    /// Optionally queries com.jamcz.powerdumper for the charging power in watts
    /// (same external app the original v11 uses).
    pub async fn battery_sample(&self, serial: &str, record_power: bool) -> Result<BatterySample, String> {
        let out = self.shell(serial, "dumpsys battery", 20).await?;
        let b = parse_battery(&out);
        let power_w = if record_power {
            match self
                .shell(
                    serial,
                    "dumpsys activity com.jamcz.powerdumper/.MainActivity power | findstr P=",
                    20,
                )
                .await
            {
                Ok(p) => {
                    let value = p
                        .split("P=")
                        .nth(1)
                        .unwrap_or("")
                        .trim()
                        .trim_end_matches('W')
                        .to_string();
                    Some(if value.is_empty() { "N/A".to_string() } else { value })
                }
                Err(_) => Some("N/A".to_string()),
            }
        } else {
            None
        };
        Ok(BatterySample {
            level: b.level,
            temp_c: b.temperature_c,
            power_w,
        })
    }

    pub async fn packages(&self, serial: &str, filter: PackageFilter) -> Result<Vec<String>, String> {
        let out = self.shell(serial, filter.command(), 40).await?;
        let mut v = parse_packages(&out);
        v.sort();
        v.dedup();
        Ok(v)
    }

    /// Current frequency of every online CPU core, in MHz (from
    /// `scaling_cur_freq`, which Android reports in kHz). Read on demand only:
    /// this replaces the original app's always-on 900 ms CpuFresher thread.
    pub async fn cpu_frequencies(&self, serial: &str) -> Result<Vec<u32>, String> {
        let out = self
            .shell(
                serial,
                "cat /sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq",
                15,
            )
            .await?;
        let freqs = parse_cpu_freq_mhz(&out);
        if freqs.is_empty() {
            Err("裝置沒有回傳任何 CPU 頻率（可能不支援 cpufreq sysfs）".to_string())
        } else {
            Ok(freqs)
        }
    }

    /// Available frequency table for one CPU core, in MHz.
    pub async fn cpu_frequency_table(&self, serial: &str, core: u32) -> Result<Vec<u32>, String> {
        if core > 63 {
            return Err("CPU 核心編號不合法".to_string());
        }
        let cmd = format!(
            "cat /sys/devices/system/cpu/cpu{core}/cpufreq/scaling_available_frequencies"
        );
        let out = self.shell(serial, &cmd, 15).await?;
        let freqs = parse_cpu_freq_mhz(&out);
        if freqs.is_empty() {
            Err(format!("CPU{core} 沒有回傳可用頻率表"))
        } else {
            Ok(freqs)
        }
    }

    pub async fn shell_action(&self, serial: &str, cmd: &str) -> Result<String, String> {
        let args = ["-s", serial, "shell", cmd];
        let out = self.run(&args, 40).await?;
        let text = format!("{}{}", out.stdout, out.stderr);
        if out.ok {
            Ok(text.trim().to_string())
        } else {
            Err(format!("命令失敗（{:?}）：{}", out.code, text.trim()))
        }
    }

    pub async fn install_apk(
        &self,
        serial: &str,
        path: &str,
        downgrade: bool,
        bypass_low_sdk: bool,
    ) -> Result<String, String> {
        let mut args: Vec<&str> = vec!["-s", serial, "install"];
        if bypass_low_sdk {
            args.push("--bypass-low-target-sdk-block");
        }
        if downgrade {
            args.push("-r");
            args.push("-d");
        }
        args.push(path);
        let out = self.run(&args, 240).await?;
        let text = format!("{}{}", out.stdout, out.stderr);
        if out.ok && text.contains("Success") {
            Ok("安裝成功".to_string())
        } else {
            Err(text.trim().to_string())
        }
    }

    /// `adb -s <serial> push <local> <remote>` for the original "发送文件"
    /// flow. The original considers the transfer successful only when adb's
    /// stdout contains "pushed".
    pub async fn push_file(
        &self,
        serial: &str,
        local: &str,
        remote: &str,
    ) -> Result<String, String> {
        let args = ["-s", serial, "push", local, remote];
        let out = self.run(&args, 240).await?;
        let text = format!("{}{}", out.stdout, out.stderr);
        if out.ok && out.stdout.to_lowercase().contains("pushed") {
            Ok("已推送".to_string())
        } else {
            Err(text.trim().to_string())
        }
    }

    pub async fn foreground_package(
        &self,
        serial: &str,
    ) -> Result<(String, String), String> {
        let dump = self
            .shell(serial, "dumpsys window | findstr mCurrentFocus", 15)
            .await?;
        Ok(crate::original_ops::parse_foreground_package(&dump))
    }

    /// Original ExtApkThread fetches `versionName=` to name the pulled APK
    /// `<pkg>_<version>.apk`. Missing/unparseable versions fall back to the
    /// package name only.
    pub async fn version_name(&self, serial: &str, pkg: &str) -> Result<String, String> {
        let out = self
            .shell(
                serial,
                &format!("dumpsys package {pkg} | findstr \"versionName=\""),
                15,
            )
            .await?;
        out.split("versionName=")
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .ok_or_else(|| "無法解析 versionName".to_string())
    }

    /// Version / SDK / ABI information shown by the original "软件信息"
    /// button (two `dumpsys package ... | findstr` queries).
    pub async fn package_info(&self, serial: &str, pkg: &str) -> Result<String, String> {
        if !is_valid_package_name(pkg) {
            return Err("套件名稱不合法".to_string());
        }
        let version_cmd = format!("dumpsys package {pkg} | findstr \"version\"");
        let abi_cmd = format!("dumpsys package {pkg} | findstr \"primaryCpuAbi\"");
        let (versions, abi) = tokio::try_join!(
            self.shell(serial, &version_cmd, 20),
            self.shell(serial, &abi_cmd, 20)
        )?;
        if versions.trim().is_empty() && abi.trim().is_empty() {
            return Err(format!("{pkg}不存在，请检查包名！"));
        }
        let clean = |s: String| {
            s.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join("\r\n")
        };
        let mut out = clean(versions);
        let abi = clean(abi);
        if !abi.is_empty() {
            if !out.is_empty() {
                out.push_str("\r\n");
            }
            out.push_str(&abi);
        }
        Ok(out)
    }

    async fn wireless_ip(&self, serial: &str) -> Result<String, String> {
        let out = self
            .shell(
                serial,
                "ip addr show to 0.0.0.0/0 scope global | findstr inet",
                15,
            )
            .await?;
        out.lines()
            .find_map(|line| {
                line.split("inet ")
                    .nth(1)
                    .and_then(|rest| rest.split('/').next())
                    .map(|ip| ip.trim().to_string())
                    .filter(|ip| !ip.is_empty())
            })
            .ok_or_else(|| format!("無法取得手機 IP：{}", out.trim()))
    }

    /// Original `RunLABADB`: phone IP, `adb tcpip 5555`, then
    /// `adb connect <ip>`. It intentionally mirrors the original commands
    /// (tcpip/connect are not prefixed with `-s`).
    pub async fn wireless_enable(&self, serial: &str) -> Result<String, String> {
        let ip = self.wireless_ip(serial).await?;
        let tcp = self.run(&["tcpip", "5555"], 20).await?;
        let tcp_text = format!("{}{}", tcp.stdout, tcp.stderr);
        if !tcp_text.contains("restarting") {
            return Err(tcp_text.trim().to_string());
        }
        let conn = self.run(&["connect", ip.as_str()], 20).await?;
        let conn_text = format!("{}{}", conn.stdout, conn.stderr);
        if conn_text.contains("connected") {
            Ok(format!("连接成功！手機 IP：{ip}"))
        } else {
            Err("连接失败！手机与电脑必须处于同一局域网，请检查网络设置！".to_string())
        }
    }

    pub async fn wireless_disable(&self, serial: &str) -> Result<String, String> {
        let out = self.run(&["-s", serial, "disconnect", serial], 20).await?;
        let text = format!("{}{}", out.stdout, out.stderr);
        if text.contains("disconnected") {
            Ok(format!("已断开 {serial}"))
        } else {
            Err(text.trim().to_string())
        }
    }

    pub async fn extract_apk(&self, serial: &str, pkg: &str, dest: &str) -> Result<String, String> {
        if !is_valid_package_name(pkg) {
            return Err("套件名稱不合法".to_string());
        }
        let pm = self.shell(serial, &format!("pm path {pkg}"), 20).await?;
        let remote = pm
            .lines()
            .find_map(|l| l.trim().strip_prefix("package:"))
            .map(|s| s.trim().to_string())
            .ok_or_else(|| format!("找不到 {pkg} 的 APK 路徑：{}", pm.trim()))?;
        if !remote.starts_with('/') || remote.contains('\n') {
            return Err(format!("裝置回傳的 APK 路徑不合法：{remote}"));
        }
        if let Some(parent) = std::path::Path::new(dest).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| format!("無法建立目錄：{e}"))?;
            }
        }
        let args = ["-s", serial, "pull", remote.as_str(), dest];
        let out = self.run(&args, 180).await?;
        let text = format!("{}{}", out.stdout, out.stderr);
        if out.ok {
            Ok(format!("已提取到 {dest}"))
        } else {
            Err(text.trim().to_string())
        }
    }

    pub async fn screenshot_png(&self, serial: &str) -> Result<Vec<u8>, String> {
        let args = ["-s", serial, "exec-out", "screencap", "-p"];
        let out = self.run_bytes(&args, 30).await?;
        if !out.ok {
            return Err(if out.stderr.trim().is_empty() {
                "screencap 失敗".to_string()
            } else {
                out.stderr.trim().to_string()
            });
        }
        if !out.bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
            return Err("裝置回傳的不是 PNG 資料".to_string());
        }
        Ok(out.bytes)
    }

    pub async fn reboot(&self, serial: &str, mode: &str) -> Result<String, String> {
        let mut args: Vec<&str> = vec!["-s", serial, "reboot"];
        if !mode.is_empty() {
            args.push(mode);
        }
        let out = self.run(&args, 20).await?;
        if out.ok {
            Ok(format!("已送出重啟指令（{}）", if mode.is_empty() { "system" } else { mode }))
        } else {
            Err(failure_text(&out))
        }
    }
}

/// Parse kHz values (one per line, or whitespace separated as returned by
/// scaling_available_frequencies) into MHz. Non-numeric tokens are ignored.
pub fn parse_cpu_freq_mhz(text: &str) -> Vec<u32> {
    text.split_whitespace()
        .filter_map(|tok| tok.parse::<u64>().ok())
        .filter(|khz| *khz > 0)
        .map(|khz| (khz / 1000) as u32)
        .collect()
}

/// Minimal command-line tokenizer for the ADB terminal (single/double quotes).
pub fn split_command_line(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut has = false;
    for ch in input.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else {
                    cur.push(ch);
                }
            }
            None => {
                if ch == '\'' || ch == '"' {
                    quote = Some(ch);
                    has = true;
                } else if ch.is_whitespace() {
                    if has {
                        out.push(std::mem::take(&mut cur));
                        has = false;
                    }
                } else {
                    cur.push(ch);
                    has = true;
                }
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackageFilter {
    All,
    User,
    System,
    Disabled,
}

impl PackageFilter {
    pub fn label(self) -> &'static str {
        match self {
            PackageFilter::All => "全部套件",
            PackageFilter::User => "第三方",
            PackageFilter::System => "系統",
            PackageFilter::Disabled => "已停用",
        }
    }

    pub fn command(self) -> &'static str {
        match self {
            PackageFilter::All => "pm list packages",
            PackageFilter::User => "pm list packages -3",
            PackageFilter::System => "pm list packages -s",
            PackageFilter::Disabled => "pm list packages -d",
        }
    }
}

/// Find a real adb.exe. Never falls back to a .cmd/.bat wrapper (that would reintroduce cmd.exe).
pub fn detect_adb(custom: &str) -> Option<String> {
    let custom = custom.trim();
    if !custom.is_empty() {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return Some(p.display().to_string());
        }
        let p2 = p.join("adb.exe");
        if p2.is_file() {
            return Some(p2.display().to_string());
        }
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("adb.exe"));
            candidates.push(dir.join("platform-tools").join("adb.exe"));
        }
    }
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Ok(sdk) = std::env::var(var) {
            candidates.push(PathBuf::from(sdk).join("platform-tools").join("adb.exe"));
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(
            PathBuf::from(local)
                .join("Android")
                .join("Sdk")
                .join("platform-tools")
                .join("adb.exe"),
        );
    }
    if let Some(path) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&path) {
            candidates.push(d.join("adb.exe"));
            candidates.push(d.join("adb").join("adb.exe"));
        }
    }
    for c in candidates {
        if c.is_file() {
            return Some(c.display().to_string());
        }
    }
    None
}

/// Resolve the value the user typed into Settings.
/// - empty: auto-detect (bundled exe dir, Android SDK, PATH)
/// - non-empty: must be an existing file, or a directory containing adb.exe;
///   do NOT silently fall back to another adb if the user's explicit path is wrong.
pub fn resolve_adb_setting(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return detect_adb("").ok_or_else(|| "找不到 adb.exe，請手動指定完整路徑".to_string());
    }
    let p = PathBuf::from(trimmed);
    let candidate = if p.is_dir() { p.join("adb.exe") } else { p };
    if candidate.is_file() {
        Ok(candidate.display().to_string())
    } else {
        Err(format!("指定的 adb.exe 不存在：{}", candidate.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_invokes_adb_directly_without_cmd_exe() {
        let cmd = build_command("C:/Android/platform-tools/adb.exe", &["-s", "SERIAL", "shell", "getprop"]);
        let std_cmd = cmd.as_std();
        assert_eq!(std_cmd.get_program().to_string_lossy(), "C:/Android/platform-tools/adb.exe");
        let args: Vec<String> = std_cmd.get_args().map(|a| a.to_string_lossy().to_string()).collect();
        assert_eq!(args, vec!["-s", "SERIAL", "shell", "getprop"]);
        assert!(!args.iter().any(|a| a == "cmd.exe" || a.eq_ignore_ascii_case("/c")));
    }

    #[test]
    fn package_filter_commands_are_exact() {
        assert_eq!(PackageFilter::User.command(), "pm list packages -3");
        assert_eq!(PackageFilter::System.command(), "pm list packages -s");
        assert_eq!(PackageFilter::Disabled.command(), "pm list packages -d");
    }

    #[test]
    fn cpu_frequencies_are_parsed_from_khz_to_mhz() {
        let cur = "1800000\r\n1800000\r\n2400000\r\n300000\r\n";
        assert_eq!(parse_cpu_freq_mhz(cur), vec![1800, 1800, 2400, 300]);
        let table = "300000 1800000 2400000 3000000 \n";
        assert_eq!(parse_cpu_freq_mhz(table), vec![300, 1800, 2400, 3000]);
        assert!(parse_cpu_freq_mhz("cat: No such file or directory").is_empty());
    }

    #[test]
    fn command_line_tokenizer_handles_quotes() {
        assert_eq!(split_command_line("devices -l"), vec!["devices", "-l"]);
        assert_eq!(split_command_line("shell \"echo hello world\""), vec!["shell", "echo hello world"]);
        assert_eq!(split_command_line("install -r 'C:\\my apps\\a.apk'"), vec!["install", "-r", "C:\\my apps\\a.apk"]);
        assert!(split_command_line("   ").is_empty());
    }

    #[test]
    fn explicit_missing_adb_path_is_rejected_not_silently_replaced() {
        let err = resolve_adb_setting(r"Z:\definitely-missing\adb.exe").unwrap_err();
        assert!(err.contains("不存在"), "unexpected error: {err}");
    }
}
