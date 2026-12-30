//! Small, pure pieces of the original v11.0.0 behaviour that are shared by
//! several UI flows: the Google package table, operation history and the
//! foreground window parser.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GooglePackage {
    pub label: &'static str,
    pub package: &'static str,
}

/// Exact order and package names from the 18 Google checkboxes in Main.cs.
pub const GOOGLE_PACKAGES: [GooglePackage; 18] = [
    GooglePackage { label: "框架", package: "com.google.android.gsf" },
    GooglePackage { label: "服务", package: "com.google.android.gms" },
    GooglePackage { label: "备份", package: "com.google.android.backuptransport" },
    GooglePackage { label: "播客", package: "com.google.android.apps.podcasts" },
    GooglePackage { label: "One", package: "com.google.android.apps.subscriptions.red" },
    GooglePackage { label: "Pay", package: "com.google.android.apps.walletnfcrel" },
    GooglePackage { label: "Youtube", package: "com.google.android.apps.youtube.music" },
    GooglePackage { label: "Chrome", package: "com.android.chrome" },
    GooglePackage { label: "键盘", package: "com.google.android.inputmethod.latin" },
    GooglePackage { label: "商店", package: "com.android.vending" },
    GooglePackage { label: "音乐", package: "com.google.android.music" },
    GooglePackage { label: "电影", package: "com.google.android.videos" },
    GooglePackage { label: "云盘", package: "com.google.android.apps.docs" },
    GooglePackage { label: "Duo", package: "com.google.android.apps.tachyon" },
    GooglePackage { label: "地图", package: "com.google.android.apps.maps" },
    GooglePackage { label: "相册", package: "com.google.android.apps.photos" },
    GooglePackage { label: "搜索", package: "com.google.android.googlequicksearchbox" },
    GooglePackage { label: "邮箱", package: "com.google.android.gm" },
];

/// `runCmd.WriteLog`: leading CRLF, timestamp, five spaces, op, five spaces,
/// package. The op strings include the original trailing alignment spaces.
pub fn history_entry(timestamp: &str, op: &str, package: &str) -> String {
    format!("\r\n{timestamp}     {op}     {package}")
}

/// Appends to `<exeDir>\Log\history.txt` as UTF-8 with no BOM. The original
/// throws if `Log` is absent; creating it is a safe robustness fix.
pub fn append_history(
    log_dir: &Path,
    timestamp: &str,
    op: &str,
    package: &str,
) -> Result<(), String> {
    std::fs::create_dir_all(log_dir)
        .map_err(|e| format!("無法建立 Log 目錄（{}）：{e}", log_dir.display()))?;
    let path = log_dir.join("history.txt");
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("無法寫入操作記錄（{}）：{e}", path.display()))?;
    file.write_all(history_entry(timestamp, op, package).as_bytes())
        .map_err(|e| format!("無法寫入操作記錄（{}）：{e}", path.display()))
}

/// Mirrors `runCmd.GetPkg`: split the `mCurrentFocus` line at `/`, take the
/// part after the last `u0 ` for the package and strip `}` from the activity.
/// Missing/unknown windows produce the original `"获取中..."` placeholder.
pub fn parse_foreground_package(window_dump: &str) -> (String, String) {
    const UNKNOWN: &str = "获取中...";
    let line = window_dump
        .lines()
        .find(|l| l.contains("mCurrentFocus="))
        .unwrap_or(window_dump);
    let mut parts = line.splitn(2, '/');
    let left = parts.next().unwrap_or("");
    let right = parts.next().unwrap_or("");
    if left.trim().is_empty() || right.trim().is_empty() || left.contains("mCurrentFocus=null") {
        return (UNKNOWN.to_string(), UNKNOWN.to_string());
    }
    let package = left
        .rsplit("u0 ")
        .next()
        .unwrap_or("")
        .trim()
        .trim_end_matches('}')
        .trim();
    let activity = right.trim().trim_end_matches('}').trim();
    if package.is_empty() || package == "null" || activity.is_empty() {
        return (UNKNOWN.to_string(), UNKNOWN.to_string());
    }
    (package.to_string(), activity.to_string())
}

/// The operation label recorded for a successful single-package action.
pub fn history_op_for_label(label: &str) -> Option<(&'static str, String)> {
    for (prefix, op) in [
        ("啟用 ", "启用      "),
        ("停用 ", "禁用      "),
        ("清除資料 ", "清除数据"),
        ("解除安裝(使用者) ", "卸载(系统软件)"),
        ("完全解除安裝 ", "卸载      "),
        ("保留資料卸載 ", "卸载(保留数据)"),
        ("啟動 ", "运行      "),
        ("強制停止 ", "强制停止"),
    ] {
        if let Some(pkg) = label.strip_prefix(prefix) {
            if !pkg.is_empty() {
                return Some((op, pkg.to_string()));
            }
        }
    }
    None
}

/// Mapping from Android API level to the `package` service transaction code
/// used by the original "卸载锁设置" feature.
pub fn uninstall_lock_code(sdk: u32) -> Option<u32> {
    match sdk {
        25 => Some(145),
        26 | 27 | 29 => Some(151),
        28 => Some(152),
        30 => Some(156),
        31 | 32 => Some(136),
        33 => Some(133),
        34 => Some(134),
        35 => Some(138),
        _ => None,
    }
}

pub fn uninstall_lock_query_command(num: u32, package: &str) -> String {
    format!("service call package {} s16 {package} i32 0", num + 1)
}

pub fn uninstall_lock_set_command(num: u32, package: &str, disable: bool) -> String {
    let value = if disable { 1 } else { 0 };
    format!("service call package {num}  s16  {package} i32 {value} i32 0")
}

/// MaterialSlider values in the original are 0..100 and multiply by 0.04.
pub fn slider_scale(value: u32) -> f32 {
    value.min(100) as f32 * 0.04
}

pub fn format_slider_scale(value: u32) -> String {
    let mut text = format!("{:.2}", slider_scale(value));
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

/// Converts the system's millisecond screen-off timeout into the seconds text
/// shown by the original "无级调节" page.
pub fn format_timeout_seconds(ms: u32) -> String {
    let mut text = format!("{:.3}", ms as f64 / 1000.0);
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

pub fn display_width_from_size(size: &str) -> Option<u32> {
    size.trim()
        .split(['x', 'X'])
        .next()
        .and_then(|w| w.trim().parse::<u32>().ok())
}

/// Original `GetDensDPI(dp, width) = round(width * 160 / dp)`.
pub fn dp_to_dpi(width: u32, dp: u32) -> Option<u32> {
    if dp == 0 || width == 0 {
        None
    } else {
        Some(((width as f64 * 160.0) / dp as f64).round() as u32)
    }
}

/// Original `GetDensDP(dpi, width) = round(width * 160 / dpi)`.
pub fn dpi_to_dp(width: u32, dpi: u32) -> Option<u32> {
    if dpi == 0 || width == 0 {
        None
    } else {
        Some(((width as f64 * 160.0) / dpi as f64).round() as u32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemePalette {
    pub primary: [u8; 3],
    pub dark: [u8; 3],
    pub light: [u8; 3],
    pub accent: [u8; 3],
    pub cpu_text: [u8; 3],
}

/// MaterialSkin colour schemes from Main.cs 5961-6005. Values outside 1..=5
/// fall back to the original default theme 3.
pub fn theme_palette(theme: u8) -> ThemePalette {
    match theme {
        1 => ThemePalette {
            primary: [55, 71, 79],
            dark: [38, 50, 56],
            light: [176, 190, 197],
            accent: [129, 212, 250],
            cpu_text: [39, 50, 55],
        },
        2 => ThemePalette {
            primary: [0, 121, 107],
            dark: [0, 77, 64],
            light: [128, 203, 196],
            accent: [255, 204, 188],
            cpu_text: [0, 121, 107],
        },
        4 => ThemePalette {
            primary: [64, 78, 231],
            dark: [35, 27, 228],
            light: [200, 203, 239],
            accent: [35, 155, 37],
            cpu_text: [231, 79, 64],
        },
        5 => ThemePalette {
            primary: [166, 152, 1],
            dark: [142, 129, 0],
            light: [224, 185, 221],
            accent: [34, 87, 254],
            cpu_text: [1, 152, 165],
        },
        _ => ThemePalette {
            primary: [63, 81, 181],
            dark: [48, 63, 159],
            light: [159, 168, 218],
            accent: [244, 143, 177],
            cpu_text: [62, 81, 180],
        },
    }
}

pub fn is_xiaomi_brand(brand: &str) -> bool {
    let brand = brand.to_lowercase();
    brand.contains("redmi") || brand.contains("xiaomi") || brand.contains("blackshark")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_table_matches_original_eighteen_entries() {
        assert_eq!(GOOGLE_PACKAGES.len(), 18);
        assert_eq!(GOOGLE_PACKAGES[0], GooglePackage {
            label: "框架",
            package: "com.google.android.gsf"
        });
        assert_eq!(GOOGLE_PACKAGES[17], GooglePackage {
            label: "邮箱",
            package: "com.google.android.gm"
        });
        assert_eq!(GOOGLE_PACKAGES[7].package, "com.android.chrome");
        assert_eq!(GOOGLE_PACKAGES[9].package, "com.android.vending");
    }

    #[test]
    fn history_entry_and_append_exactly_match_original_format() {
        let entry = history_entry(
            "2026-12-31_04:15:00",
            "启用      ",
            "com.example.app",
        );
        assert_eq!(
            entry,
            "\r\n2026-12-31_04:15:00     启用           com.example.app"
        );
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp")
            .join(format!("gaoji-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        append_history(&dir, "2026-12-31_04:15:00", "启用      ", "com.a").unwrap();
        append_history(&dir, "2026-12-31_04:15:01", "禁用      ", "com.b").unwrap();
        let bytes = std::fs::read(dir.join("history.txt")).unwrap();
        assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        let text = String::from_utf8(bytes).unwrap();
        assert_eq!(
            text,
            "\r\n2026-12-31_04:15:00     启用           com.a\r\n2026-12-31_04:15:01     禁用           com.b"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn foreground_parser_handles_window_line_and_unknown() {
        let dump = "  mCurrentFocus=Window{af23c9d u0 com.android.settings/com.android.settings.Settings}\r\n";
        assert_eq!(
            parse_foreground_package(dump),
            (
                "com.android.settings".to_string(),
                "com.android.settings.Settings".to_string()
            )
        );
        assert_eq!(
            parse_foreground_package("  mCurrentFocus=null\r\n"),
            ("获取中...".to_string(), "获取中...".to_string())
        );
        assert_eq!(
            parse_foreground_package(""),
            ("获取中...".to_string(), "获取中...".to_string())
        );
    }

    #[test]
    fn package_action_labels_map_to_original_history_ops() {
        assert_eq!(
            history_op_for_label("啟用 com.a"),
            Some(("启用      ", "com.a".to_string()))
        );
        assert_eq!(
            history_op_for_label("完全解除安裝 com.b"),
            Some(("卸载      ", "com.b".to_string()))
        );
        assert_eq!(history_op_for_label("Google 批次"), None);
    }

    #[test]
    fn uninstall_lock_codes_and_commands_match_original_table() {
        assert_eq!(uninstall_lock_code(24), None);
        assert_eq!(uninstall_lock_code(25), Some(145));
        assert_eq!(uninstall_lock_code(27), Some(151));
        assert_eq!(uninstall_lock_code(28), Some(152));
        assert_eq!(uninstall_lock_code(30), Some(156));
        assert_eq!(uninstall_lock_code(31), Some(136));
        assert_eq!(uninstall_lock_code(33), Some(133));
        assert_eq!(uninstall_lock_code(35), Some(138));
        assert_eq!(uninstall_lock_code(36), None);
        assert_eq!(
            uninstall_lock_query_command(133, "com.a"),
            "service call package 134 s16 com.a i32 0"
        );
        assert_eq!(
            uninstall_lock_set_command(133, "com.a", true),
            "service call package 133  s16  com.a i32 1 i32 0"
        );
        assert_eq!(
            uninstall_lock_set_command(133, "com.a", false),
            "service call package 133  s16  com.a i32 0 i32 0"
        );
    }

    #[test]
    fn slider_scale_uses_original_0_04_step_and_trims_output() {
        assert_eq!(slider_scale(0), 0.0);
        assert!((slider_scale(1) - 0.04).abs() < 1e-6);
        assert_eq!(format_slider_scale(0), "0");
        assert_eq!(format_slider_scale(1), "0.04");
        assert_eq!(format_slider_scale(25), "1");
        assert_eq!(format_slider_scale(30), "1.2");
        assert_eq!(format_slider_scale(75), "3");
        assert_eq!(format_slider_scale(100), "4");
        assert_eq!(format_timeout_seconds(60_000), "60");
        assert_eq!(format_timeout_seconds(12_500), "12.5");
        assert_eq!(format_timeout_seconds(2_147_483_647), "2147483.647");
    }

    #[test]
    fn display_density_conversions_match_original_rounding() {
        assert_eq!(display_width_from_size("1080x2400"), Some(1080));
        assert_eq!(display_width_from_size("720X1600"), Some(720));
        assert_eq!(display_width_from_size(""), None);
        assert_eq!(dp_to_dpi(1080, 360), Some(480));
        assert_eq!(dp_to_dpi(1080, 0), None);
        assert_eq!(dpi_to_dp(1080, 440), Some(393));
        assert_eq!(dpi_to_dp(1080, 0), None);
    }

    #[test]
    fn theme_palettes_match_the_five_original_schemes() {
        let t1 = theme_palette(1);
        assert_eq!(t1.primary, [55, 71, 79]);
        assert_eq!(t1.cpu_text, [39, 50, 55]);
        let t2 = theme_palette(2);
        assert_eq!(t2.accent, [255, 204, 188]);
        let t3 = theme_palette(3);
        assert_eq!(t3.primary, [63, 81, 181]);
        assert_eq!(t3.cpu_text, [62, 81, 180]);
        let t4 = theme_palette(4);
        assert_eq!(t4.light, [200, 203, 239]);
        assert_eq!(t4.cpu_text, [231, 79, 64]);
        let t5 = theme_palette(5);
        assert_eq!(t5.primary, [166, 152, 1]);
        assert_eq!(t5.accent, [34, 87, 254]);
        assert_eq!(theme_palette(99), t3);
    }

    #[test]
    fn xiaomi_brand_matching_covers_redmi_xiaomi_and_blackshark() {
        assert!(is_xiaomi_brand("Redmi"));
        assert!(is_xiaomi_brand("Xiaomi"));
        assert!(is_xiaomi_brand("blackshark"));
        assert!(!is_xiaomi_brand("Google"));
        assert!(!is_xiaomi_brand(""));
    }
}
