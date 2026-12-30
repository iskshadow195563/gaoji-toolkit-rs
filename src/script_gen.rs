//! Original v11.0.0 control-script workflow.
//!
//! The original application edits real `Script\*.bat` files. The helper forms
//! insert cmd.exe fragments into the selected range of `BatScript`, and
//! "保存并运行" writes the file and hands it to Windows ShellExecute.
//! Keeping the generators as pure functions makes every trailing space and
//! CRLF sequence testable without starting the GUI.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const AUTO_DELAY_FRAGMENT: &str =
    "echo 延时1秒\r\nchoice /t 1 /d y /n >nul \r\n\r\n";

/// The directory next to the running executable, matching
/// `Application.StartupPath + "\Script"` in the original.
pub fn script_dir_for_exe(exe_dir: &Path) -> PathBuf {
    exe_dir.join("Script")
}

pub fn default_script_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(script_dir_for_exe))
        .unwrap_or_else(|| PathBuf::from("Script"))
}

pub fn ensure_script_dir(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("無法建立 Script 目錄（{}）：{e}", dir.display()))
}

/// Names of regular `.bat` files in the script directory.
pub fn list_scripts(dir: &Path) -> Result<Vec<String>, String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("無法讀取 Script 目錄（{}）：{e}", dir.display())),
    };
    let mut names = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("bat"))
            .unwrap_or(false)
        {
            names.push(name.to_string());
        }
    }
    names.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()).then(a.cmp(b)));
    Ok(names)
}

fn valid_file_component(name: &str) -> bool {
    if name.is_empty() || name.chars().count() > 240 || name == "." || name == ".." {
        return false;
    }
    if name.ends_with(' ') || name.ends_with('.') {
        return false;
    }
    !name.chars().any(|c| {
        c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
    })
}

fn script_path(dir: &Path, file_name: &str) -> Result<PathBuf, String> {
    if !valid_file_component(file_name) {
        return Err("脚本名称无效（不可含路径分隔符或 Windows 保留字符）".to_string());
    }
    if !file_name.to_lowercase().ends_with(".bat") {
        return Err("脚本文件名必须以 .bat 结尾".to_string());
    }
    Ok(dir.join(file_name))
}

pub fn normalize_crlf(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 16);
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push_str("\r\n");
            }
            '\n' => out.push_str("\r\n"),
            _ => out.push(ch),
        }
    }
    out
}

fn decode_script_bytes(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let words: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&words);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let words: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&words);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

pub fn read_script(dir: &Path, file_name: &str) -> Result<String, String> {
    let path = script_path(dir, file_name)?;
    let bytes = fs::read(&path).map_err(|e| format!("無法讀取腳本（{}）：{e}", path.display()))?;
    Ok(decode_script_bytes(&bytes))
}

/// Writes UTF-8 without BOM, matching `File.WriteAllText` on .NET Framework.
pub fn write_script(dir: &Path, file_name: &str, text: &str) -> Result<PathBuf, String> {
    let path = script_path(dir, file_name)?;
    ensure_script_dir(dir)?;
    let normalized = normalize_crlf(text);
    let mut file = fs::File::create(&path)
        .map_err(|e| format!("無法寫入腳本（{}）：{e}", path.display()))?;
    file.write_all(normalized.as_bytes())
        .map_err(|e| format!("無法寫入腳本（{}）：{e}", path.display()))?;
    Ok(path)
}

/// Exact template from `newScriptFile2Gen.ChangeBatPer_Click`.
pub fn new_script_template(name: &str, author: &str, time: &str) -> String {
    format!(
        "chcp 65001\r\n@echo off \r\necho 脚本名称[{name}]\r\necho 作者[{author}]\r\necho 创建日期[{time}]\r\n\r\nrem ======= 请从以下位置开始编辑脚本 =======\r\n\r\n"
    )
}

/// Creates `Script\<name>.bat`. Existing files are never overwritten.
pub fn create_script(
    dir: &Path,
    name: &str,
    author: &str,
    time: &str,
) -> Result<PathBuf, String> {
    if !valid_file_component(name) {
        return Err("脚本名称无效（不可含路径分隔符或 Windows 保留字符）".to_string());
    }
    let file_name = format!("{name}.bat");
    let path = script_path(dir, &file_name)?;
    ensure_script_dir(dir)?;
    if path.exists() {
        return Err("文件已存在！".to_string());
    }
    let text = new_script_template(name, author, time);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| format!("無法建立腳本（{}）：{e}", path.display()))?;
    file.write_all(text.as_bytes())
        .map_err(|e| format!("無法寫入腳本（{}）：{e}", path.display()))?;
    Ok(path)
}

/// Replaces the selected character range (or inserts at the caret) and returns
/// the new text plus the caret position at the end of the inserted fragment.
pub fn replace_char_range(
    text: &str,
    start_char: usize,
    end_char: usize,
    fragment: &str,
) -> (String, usize) {
    let char_len = text.chars().count();
    let mut start = start_char.min(char_len);
    let mut end = end_char.min(char_len);
    if start > end {
        std::mem::swap(&mut start, &mut end);
    }
    let start_byte = text
        .char_indices()
        .nth(start)
        .map(|(i, _)| i)
        .unwrap_or(text.len());
    let end_byte = text
        .char_indices()
        .nth(end)
        .map(|(i, _)| i)
        .unwrap_or(text.len());
    let mut out = String::with_capacity(text.len() + fragment.len());
    out.push_str(&text[..start_byte]);
    out.push_str(fragment);
    out.push_str(&text[end_byte..]);
    let caret = start + fragment.chars().count();
    (out, caret)
}

fn with_auto_delay(fragment: String, auto_delay: bool) -> String {
    if auto_delay {
        fragment + AUTO_DELAY_FRAGMENT
    } else {
        fragment
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySim {
    Home,
    Back,
    Recent,
    Lock,
    Screenshot,
    Mute,
}

impl KeySim {
    fn command(self) -> (&'static str, &'static str) {
        match self {
            KeySim::Home => ("input keyevent 3 ", "模拟主页键"),
            KeySim::Back => ("input keyevent 4 ", "返回键"),
            KeySim::Recent => ("input keyevent 187 ", "多任务"),
            KeySim::Lock => ("input keyevent 26 ", "锁屏"),
            KeySim::Screenshot => (
                "/system/bin/screencap -p /sdcard/screen.png",
                "截屏",
            ),
            KeySim::Mute => ("input keyevent 164 ", "静音"),
        }
    }
}

pub fn key_fragment(serial: &str, key: KeySim, auto_delay: bool) -> String {
    let (cmd, echo) = key.command();
    let base = format!("adb -s {serial} shell {cmd}\r\necho {echo}\r\n\r\n");
    with_auto_delay(base, auto_delay)
}

/// `runCtl2Gen.DelayOK_Click`: custom delay, no AutoDelay check.
pub fn delay_fragment(seconds: &str) -> String {
    format!("echo 延时{seconds}秒\r\nchoice /t {seconds} /d y /n >nul \r\n\r\n")
}

/// `runCtl2Gen.LoopOK_Click`: the generated skeleton, preserving the
/// original two spaces after `goto` in the exit branch.
pub fn loop_fragment(var: &str, count: i64, auto_delay: bool) -> Result<String, String> {
    if var.trim().is_empty() {
        return Err("变量名不能为空".to_string());
    }
    let exit_at = count
        .checked_add(1)
        .ok_or_else(|| "循环次数过大".to_string())?;
    let skeleton = format!(
        "set {var}=0\r\n:{var}\r\nset /a {var}+=1\r\nIf %{var}%=={exit_at} goto  {var}{var}\r\necho 第 %{var}% 次循环\r\n\r\ngoto {var}\r\n:{var}{var}\r\n"
    );
    Ok(with_auto_delay(skeleton, auto_delay))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoftwareAction {
    Launch,
    StartActivity,
    ForceStop,
    Uninstall,
}

impl SoftwareAction {
    pub fn label(self) -> &'static str {
        match self {
            SoftwareAction::Launch => "启动软件",
            SoftwareAction::StartActivity => "启动活动",
            SoftwareAction::ForceStop => "强行停止",
            SoftwareAction::Uninstall => "卸载软件",
        }
    }

    fn command(self, pkg: &str) -> (String, String) {
        match self {
            SoftwareAction::Launch => (
                format!("monkey -p {pkg} -c android.intent.category.LAUNCHER 1"),
                format!("启动活动：{pkg}"),
            ),
            SoftwareAction::StartActivity => (
                format!("am start -n {pkg}"),
                format!("启动活动：{pkg}"),
            ),
            SoftwareAction::ForceStop => (
                format!("am force-stop {pkg}"),
                format!("强制停止：{pkg}"),
            ),
            SoftwareAction::Uninstall => (
                format!("pm uninstall {pkg}"),
                format!("卸载软件：{pkg}"),
            ),
        }
    }
}

pub fn software_fragment(
    serial: &str,
    action: SoftwareAction,
    pkg: &str,
    auto_delay: bool,
) -> String {
    let (cmd, echo) = action.command(pkg);
    let base = format!("adb -s {serial} shell {cmd}\r\necho {echo}\r\n\r\n");
    with_auto_delay(base, auto_delay)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemAction {
    Poweroff,
    Reboot,
    Recovery,
    Fastboot,
}

impl SystemAction {
    pub fn label(self) -> &'static str {
        match self {
            SystemAction::Poweroff => "关机(Poweroff)",
            SystemAction::Reboot => "重启(Reboot)",
            SystemAction::Recovery => "恢复模式(Recovery)",
            SystemAction::Fastboot => "线刷模式(Fastboot)",
        }
    }
}

/// These four original buttons do not consult the AutoDelay switch.
/// Recovery/Fastboot deliberately omit `-s <serial>` and use the original
/// `adb reboot fastboot` wording (not `adb reboot bootloader`).
pub fn system_fragment(serial: &str, action: SystemAction) -> String {
    match action {
        SystemAction::Poweroff => format!(
            "adb -s {serial} shell reboot -p\r\necho 执行关机命令\r\n\r\n"
        ),
        SystemAction::Reboot => {
            format!("adb -s {serial} shell reboot\r\necho 执行重启命令\r\n\r\n")
        }
        SystemAction::Recovery => "adb reboot recovery\r\necho 进入Recovery\r\n\r\n".to_string(),
        SystemAction::Fastboot => "adb reboot fastboot\r\necho 进入Fastboot\r\n\r\n".to_string(),
    }
}

/// `sysCtl2Gen.SaveOne_Click`. In the original the appended delay is controlled
/// by `Main.CheckBox1` ("显秒" on the system-UI tab), not by AutoDelay.
pub fn input_text_fragment(
    serial: &str,
    text: &str,
    delay_from_clock_seconds: bool,
) -> String {
    let base = format!(
        "adb -s {serial} shell input text \"{text}\"\r\necho 发送字符：{text}\r\n\r\n"
    );
    with_auto_delay(base, delay_from_clock_seconds)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchMode {
    Tap,
    LongPress,
}

impl TouchMode {
    pub fn label(self) -> &'static str {
        match self {
            TouchMode::Tap => "点击",
            TouchMode::LongPress => "长按",
        }
    }
}

pub fn touch_fragment(
    serial: &str,
    mode: TouchMode,
    x: &str,
    y: &str,
    ms: &str,
    auto_delay: bool,
) -> String {
    let base = match mode {
        TouchMode::Tap => format!(
            "adb -s {serial} shell input tap {x} {y}\r\necho 点击：{x} {y}\r\n\r\n"
        ),
        TouchMode::LongPress => format!(
            "adb -s {serial} shell input swipe {x} {y} {x} {y} {ms}\r\necho 点击：{x} {y}，持续 {ms} 毫秒\r\n\r\n"
        ),
    };
    with_auto_delay(base, auto_delay)
}

/// `TouchSimuCtl.SaveSwipe_Click`. The appended delay is controlled by the
/// original `Main.CheckBox1` ("显秒"), not by AutoDelay.
pub fn swipe_fragment(
    serial: &str,
    x1: &str,
    y1: &str,
    x2: &str,
    y2: &str,
    ms: &str,
    delay_from_clock_seconds: bool,
) -> String {
    let base = format!(
        "adb -s {serial} shell input swipe {x1} {y1} {x2} {y2} {ms}\r\necho 从：{x1} {y1} 滑动到 {x2} {y2}，持续 {ms} 毫秒\r\n\r\n"
    );
    with_auto_delay(base, delay_from_clock_seconds)
}

/// Direct command used by the two pointer-location buttons. The original has
/// two spaces between `pointer_location` and the value.
pub fn pointer_location_command(enable: bool) -> String {
    format!(
        "settings put system pointer_location  {}",
        if enable { 1 } else { 0 }
    )
}

/// Like `Process.Start("...\Script\name.bat")`: hand the .bat to Windows in a
/// new console instead of parsing it as a line-by-line adb shell script.
pub fn launch_bat(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = Command::new("cmd.exe");
        cmd.arg("/C")
            .arg("start")
            .arg("")
            .arg("cmd.exe")
            .arg("/C")
            .arg("call")
            .arg(path)
            .current_dir(path.parent().unwrap_or_else(|| Path::new(".")))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("無法啟動腳本（{}）：{e}", path.display()))
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Windows 批次檔只能在 Windows 上執行".to_string())
    }
}

/// Opens a URL through the Windows shell without inheriting the GUI's stdio
/// handles (used by the original first-entry `assHelp` tutorial link).
pub fn open_url(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("cmd.exe")
            .arg("/C")
            .arg("start")
            .arg("")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("無法開啟瀏覽器：{e}"))
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        Ok(())
    }
}

/// The original initializes the "时间" field with the local date/time string.
pub fn now_local_datetime() -> String {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime {
            year: u16,
            month: u16,
            day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            milliseconds: u16,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(lp_system_time: *mut SystemTime);
        }
        let mut st = SystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        unsafe {
            GetLocalTime(&mut st);
        }
        format!(
            "{}/{}/{} {}:{:02}:{:02}",
            st.year, st.month, st.day, st.hour, st.minute, st.second
        )
    }
    #[cfg(not(windows))]
    {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp")
            .join(format!("gaoji-script-{tag}-{}-{nanos}", std::process::id()))
    }

    #[test]
    fn new_script_template_is_exact_utf8_crlf() {
        let text = new_script_template("测试", "作者", "2026/12/31 4:15:00");
        assert_eq!(
            text,
            "chcp 65001\r\n@echo off \r\necho 脚本名称[测试]\r\necho 作者[作者]\r\necho 创建日期[2026/12/31 4:15:00]\r\n\r\nrem ======= 请从以下位置开始编辑脚本 =======\r\n\r\n"
        );
        assert_eq!(text.matches("\r\n").count(), 8);
        assert!(!text.starts_with('\u{feff}'));
    }

    #[test]
    fn key_fragments_keep_original_trailing_spaces_and_mute_keycode() {
        assert_eq!(
            key_fragment("DEV", KeySim::Home, false),
            "adb -s DEV shell input keyevent 3 \r\necho 模拟主页键\r\n\r\n"
        );
        assert_eq!(
            key_fragment("DEV", KeySim::Back, false),
            "adb -s DEV shell input keyevent 4 \r\necho 返回键\r\n\r\n"
        );
        assert_eq!(
            key_fragment("DEV", KeySim::Recent, false),
            "adb -s DEV shell input keyevent 187 \r\necho 多任务\r\n\r\n"
        );
        assert_eq!(
            key_fragment("DEV", KeySim::Lock, false),
            "adb -s DEV shell input keyevent 26 \r\necho 锁屏\r\n\r\n"
        );
        assert_eq!(
            key_fragment("DEV", KeySim::Screenshot, false),
            "adb -s DEV shell /system/bin/screencap -p /sdcard/screen.png\r\necho 截屏\r\n\r\n"
        );
        assert_eq!(
            key_fragment("DEV", KeySim::Mute, false),
            "adb -s DEV shell input keyevent 164 \r\necho 静音\r\n\r\n"
        );
        assert_eq!(
            key_fragment("DEV", KeySim::Home, true),
            format!(
                "adb -s DEV shell input keyevent 3 \r\necho 模拟主页键\r\n\r\n{}",
                AUTO_DELAY_FRAGMENT
            )
        );
        assert_eq!(
            AUTO_DELAY_FRAGMENT,
            "echo 延时1秒\r\nchoice /t 1 /d y /n >nul \r\n\r\n"
        );
    }

    #[test]
    fn delay_and_loop_fragments_are_exact() {
        assert_eq!(
            delay_fragment("5"),
            "echo 延时5秒\r\nchoice /t 5 /d y /n >nul \r\n\r\n"
        );
        assert_eq!(
            loop_fragment("n", 5, false).unwrap(),
            "set n=0\r\n:n\r\nset /a n+=1\r\nIf %n%==6 goto  nn\r\necho 第 %n% 次循环\r\n\r\ngoto n\r\n:nn\r\n"
        );
        assert_eq!(
            loop_fragment("i", 0, true).unwrap(),
            format!(
                "set i=0\r\n:i\r\nset /a i+=1\r\nIf %i%==1 goto  ii\r\necho 第 %i% 次循环\r\n\r\ngoto i\r\n:ii\r\n{}",
                AUTO_DELAY_FRAGMENT
            )
        );
        assert!(loop_fragment("", 1, false).is_err());
        assert!(loop_fragment("n", i64::MAX, false).is_err());
    }

    #[test]
    fn software_and_system_fragments_match_original_strings() {
        assert_eq!(
            software_fragment("DEV", SoftwareAction::Launch, "com.a", false),
            "adb -s DEV shell monkey -p com.a -c android.intent.category.LAUNCHER 1\r\necho 启动活动：com.a\r\n\r\n"
        );
        assert_eq!(
            software_fragment("DEV", SoftwareAction::StartActivity, "com.a/.Main", false),
            "adb -s DEV shell am start -n com.a/.Main\r\necho 启动活动：com.a/.Main\r\n\r\n"
        );
        assert_eq!(
            software_fragment("DEV", SoftwareAction::ForceStop, "com.a", false),
            "adb -s DEV shell am force-stop com.a\r\necho 强制停止：com.a\r\n\r\n"
        );
        assert_eq!(
            software_fragment("DEV", SoftwareAction::Uninstall, "com.a", true),
            format!(
                "adb -s DEV shell pm uninstall com.a\r\necho 卸载软件：com.a\r\n\r\n{}",
                AUTO_DELAY_FRAGMENT
            )
        );

        assert_eq!(
            system_fragment("DEV", SystemAction::Poweroff),
            "adb -s DEV shell reboot -p\r\necho 执行关机命令\r\n\r\n"
        );
        assert_eq!(
            system_fragment("DEV", SystemAction::Reboot),
            "adb -s DEV shell reboot\r\necho 执行重启命令\r\n\r\n"
        );
        assert_eq!(
            system_fragment("DEV", SystemAction::Recovery),
            "adb reboot recovery\r\necho 进入Recovery\r\n\r\n"
        );
        assert_eq!(
            system_fragment("DEV", SystemAction::Fastboot),
            "adb reboot fastboot\r\necho 进入Fastboot\r\n\r\n"
        );
        assert_eq!(
            input_text_fragment("DEV", "abc 123", false),
            "adb -s DEV shell input text \"abc 123\"\r\necho 发送字符：abc 123\r\n\r\n"
        );
        assert_eq!(
            input_text_fragment("DEV", "abc", true),
            format!(
                "adb -s DEV shell input text \"abc\"\r\necho 发送字符：abc\r\n\r\n{}",
                AUTO_DELAY_FRAGMENT
            )
        );
    }

    #[test]
    fn touch_fragments_match_original_strings() {
        assert_eq!(
            touch_fragment("DEV", TouchMode::Tap, "100", "200", "", false),
            "adb -s DEV shell input tap 100 200\r\necho 点击：100 200\r\n\r\n"
        );
        assert_eq!(
            touch_fragment("DEV", TouchMode::LongPress, "100", "200", "800", false),
            "adb -s DEV shell input swipe 100 200 100 200 800\r\necho 点击：100 200，持续 800 毫秒\r\n\r\n"
        );
        assert_eq!(
            touch_fragment("DEV", TouchMode::LongPress, "100", "200", "800", true),
            format!(
                "adb -s DEV shell input swipe 100 200 100 200 800\r\necho 点击：100 200，持续 800 毫秒\r\n\r\n{}",
                AUTO_DELAY_FRAGMENT
            )
        );
        assert_eq!(
            swipe_fragment("DEV", "1", "2", "3", "4", "500", false),
            "adb -s DEV shell input swipe 1 2 3 4 500\r\necho 从：1 2 滑动到 3 4，持续 500 毫秒\r\n\r\n"
        );
        assert_eq!(
            swipe_fragment("DEV", "1", "2", "3", "4", "500", true),
            format!(
                "adb -s DEV shell input swipe 1 2 3 4 500\r\necho 从：1 2 滑动到 3 4，持续 500 毫秒\r\n\r\n{}",
                AUTO_DELAY_FRAGMENT
            )
        );
        assert_eq!(
            pointer_location_command(true),
            "settings put system pointer_location  1"
        );
        assert_eq!(
            pointer_location_command(false),
            "settings put system pointer_location  0"
        );
    }

    #[test]
    fn insertion_replaces_selection_or_inserts_at_caret_and_collapses_after_fragment() {
        let (out, caret) = replace_char_range("开始END结束", 2, 5, "片段\r\n");
        assert_eq!(out, "开始片段\r\n结束");
        assert_eq!(caret, "开始片段\r\n".chars().count());
        let (out, caret) = replace_char_range("你好世界", 2, 2, "X");
        assert_eq!(out, "你好X世界");
        assert_eq!(caret, 3);
        let (out, caret) = replace_char_range("abc", 99, 99, "!");
        assert_eq!(out, "abc!");
        assert_eq!(caret, 4);
        let (out, _) = replace_char_range("你好", 4, 1, "X");
        assert_eq!(out, "你X");
    }

    #[test]
    fn crlf_normalization_handles_all_newline_forms() {
        assert_eq!(normalize_crlf("a\nb\r\nc\rd"), "a\r\nb\r\nc\r\nd");
        assert_eq!(normalize_crlf("a\r\r\nb\n"), "a\r\n\r\nb\r\n");
    }

    #[test]
    fn script_store_lists_reads_writes_and_refuses_overwrite_and_traversal() {
        let dir = temp_dir("store");
        let created = create_script(&dir, "演示", "作者", "2026/12/31 4:15:00").unwrap();
        assert_eq!(created.file_name().unwrap(), "演示.bat");
        assert_eq!(list_scripts(&dir).unwrap(), vec!["演示.bat"]);
        assert!(create_script(&dir, "演示", "作者", "time").is_err());
        assert!(create_script(&dir, "..\\逃逸", "作者", "time").is_err());
        assert!(read_script(&dir, "..\\逃逸.bat").is_err());

        let path = write_script(&dir, "演示.bat", "chcp 65001\necho 中文\n").unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        assert_eq!(String::from_utf8(bytes).unwrap(), "chcp 65001\r\necho 中文\r\n");
        assert_eq!(read_script(&dir, "演示.bat").unwrap(), "chcp 65001\r\necho 中文\r\n");

        fs::write(dir.join("utf16.bat"), b"\xFF\xFEc\x00h\x00c\x00p\x00").unwrap();
        assert_eq!(read_script(&dir, "utf16.bat").unwrap(), "chcp");
        fs::write(dir.join("notbat.txt"), "ignored").unwrap();
        assert_eq!(list_scripts(&dir).unwrap(), vec!["utf16.bat", "演示.bat"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn launch_bat_hands_the_file_to_windows_cmd() {
        let dir = temp_dir("launch with spaces");
        fs::create_dir_all(&dir).unwrap();
        let marker = dir.join("launched.txt");
        let bat = dir.join("启动测试.bat");
        fs::write(
            &bat,
            format!("@echo off\r\n>\"{}\" echo launched\r\n", marker.display()),
        )
        .unwrap();
        launch_bat(&bat).unwrap();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(6) && !marker.exists() {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(marker.exists(), "the .bat should have been executed by cmd.exe");
        assert_eq!(fs::read_to_string(&marker).unwrap().trim(), "launched");
        let _ = fs::remove_dir_all(&dir);
    }
}
