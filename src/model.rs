use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub serial: String,
    pub state: String,
    pub model: Option<String>,
    pub product: Option<String>,
    pub device: Option<String>,
    pub transport_id: Option<String>,
}

impl Device {
    pub fn is_online(&self) -> bool {
        self.state == "device"
    }

    pub fn display_model(&self) -> String {
        self.model.clone().unwrap_or_else(|| "Android".to_string())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BatteryInfo {
    pub level: Option<u32>,
    pub temperature_c: Option<f32>,
    pub voltage_v: Option<f32>,
    pub status_code: Option<u32>,
    pub ac: bool,
    pub usb: bool,
    pub wireless: bool,
}

impl BatteryInfo {
    pub fn status_text(&self) -> String {
        match self.status_code {
            Some(2) => "充電中".to_string(),
            Some(3) => "放電中".to_string(),
            Some(4) => "未充電".to_string(),
            Some(5) => "已充滿".to_string(),
            Some(_) => "未知".to_string(),
            None => "未知".to_string(),
        }
    }

    pub fn power_text(&self) -> String {
        let mut v = Vec::new();
        if self.ac {
            v.push("AC");
        }
        if self.usb {
            v.push("USB");
        }
        if self.wireless {
            v.push("無線");
        }
        if v.is_empty() {
            "電池".to_string()
        } else {
            v.join(" / ")
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeviceOverview {
    pub brand: String,
    pub model: String,
    pub odm: String,
    pub android: String,
    pub sdk: String,
    pub abi: String,
    pub soc: String,
    pub board_id: String,
    pub kernel: String,
    pub flash_type: String,
    pub uptime_secs: Option<u64>,
    pub build_id: String,
    pub fingerprint: String,
    pub serial: String,
    pub wm_size: String,
    pub wm_density: String,
    pub battery: BatteryInfo,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisplayState {
    pub wm_size: String,
    pub wm_density: String,
    pub font_scale: f32,
    pub window_scale: f32,
    pub transition_scale: f32,
    pub animator_scale: f32,
    pub screen_timeout_ms: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemUiState {
    pub icon_blacklist: String,
    pub clock_seconds: bool,
    pub hide_rotation_suggestions: bool,
    pub policy_control: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BatterySample {
    pub level: Option<u32>,
    pub temp_c: Option<f32>,
    pub power_w: Option<String>,
}

pub fn parse_devices(text: &str) -> Vec<Device> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("List of devices") || line.starts_with('*') {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let mut dev = Device {
            serial: parts[0].to_string(),
            state: parts[1].to_string(),
            model: None,
            product: None,
            device: None,
            transport_id: None,
        };
        for tok in &parts[2..] {
            if let Some((k, v)) = tok.split_once(':') {
                match k {
                    "model" => dev.model = Some(v.replace('_', " ")),
                    "product" => dev.product = Some(v.to_string()),
                    "device" => dev.device = Some(v.to_string()),
                    "transport_id" => dev.transport_id = Some(v.to_string()),
                    _ => {}
                }
            }
        }
        out.push(dev);
    }
    out
}

pub fn parse_getprop(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix('[') else { continue };
        let Some(pos) = rest.find("]: [") else { continue };
        let key = &rest[..pos];
        let tail = &rest[pos + 4..];
        let value = tail.strip_suffix(']').unwrap_or(tail);
        map.insert(key.to_string(), value.to_string());
    }
    map
}

pub fn parse_display_size(text: &str) -> String {
    let mut physical: Option<String> = None;
    let mut override_size: Option<String> = None;
    for line in text.lines() {
        let l = line.trim();
        if let Some(v) = l.strip_prefix("Override size:") {
            override_size = Some(v.trim().to_string());
        } else if let Some(v) = l.strip_prefix("Physical size:") {
            physical = Some(v.trim().to_string());
        }
    }
    override_size
        .or(physical)
        .unwrap_or_else(|| text.trim().to_string())
}

pub fn parse_density(text: &str) -> String {
    let mut physical: Option<String> = None;
    let mut override_density: Option<String> = None;
    for line in text.lines() {
        let l = line.trim();
        if let Some(v) = l.strip_prefix("Override density:") {
            override_density = Some(v.trim().to_string());
        } else if let Some(v) = l.strip_prefix("Physical density:") {
            physical = Some(v.trim().to_string());
        }
    }
    override_density
        .or(physical)
        .unwrap_or_else(|| text.trim().to_string())
}

pub fn parse_battery(text: &str) -> BatteryInfo {
    let mut b = BatteryInfo::default();
    for line in text.lines() {
        let l = line.trim();
        let Some((k, v)) = l.split_once(':') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "level" => b.level = v.parse().ok(),
            "temperature" => b.temperature_c = v.parse::<f32>().ok().map(|t| t / 10.0),
            "voltage" => b.voltage_v = v.parse::<f32>().ok().map(|v| v / 1000.0),
            "status" => b.status_code = v.parse().ok(),
            "AC powered" => b.ac = v.eq_ignore_ascii_case("true"),
            "USB powered" => b.usb = v.eq_ignore_ascii_case("true"),
            "Wireless powered" => b.wireless = v.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    b
}

pub fn parse_packages(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if let Some(p) = l.strip_prefix("package:") {
            let p = p.trim();
            if !p.is_empty() {
                out.push(p.to_string());
            }
        }
    }
    out
}

pub fn parse_float(text: &str) -> Option<f32> {
    text.trim().parse::<f32>().ok()
}

pub fn parse_timeout_ms(text: &str) -> Option<u32> {
    text.trim().parse::<u32>().ok()
}

/// Keep a suffix of at most `keep_bytes` bytes without ever cutting inside a
/// multi-byte UTF-8 character. Used for terminal/script output truncation;
/// slicing at `len - n` directly can panic when n lands mid-character (CJK).
pub fn trim_output_tail(s: &mut String, keep_bytes: usize) {
    if s.len() <= keep_bytes {
        return;
    }
    let mut start = s.len() - keep_bytes;
    while start < s.len() && !s.is_char_boundary(start) {
        start += 1;
    }
    s.drain(..start);
}

/// Human-readable screen timeout. Android uses INT32_MAX (2147483647 ms) for
/// "never"; keep that exact value when round-tripping through the UI.
pub fn timeout_label(ms: u32) -> String {
    if ms >= 2_000_000_000 {
        "永不（系統最大值）".to_string()
    } else if ms >= 60_000 {
        format!("{:.1} 秒（{:.1} 分）", ms as f64 / 1000.0, ms as f64 / 60_000.0)
    } else {
        format!("{:.1} 秒", ms as f64 / 1000.0)
    }
}

pub fn build_overview(
    props: &HashMap<String, String>,
    wm_size_out: &str,
    wm_density_out: &str,
    battery: BatteryInfo,
    fallback_serial: &str,
) -> DeviceOverview {
    let get = |k: &str| props.get(k).cloned().unwrap_or_default();
    let model = {
        let m = get("ro.product.marketname");
        if m.is_empty() {
            get("ro.product.model")
        } else {
            m
        }
    };
    let soc = ["ro.soc.model", "ro.board.platform", "ro.hardware"]
        .iter()
        .map(|k| get(k))
        .find(|v| !v.is_empty())
        .unwrap_or_default();
    let serial = {
        let s = get("ro.serialno");
        let s2 = get("ro.boot.serialno");
        if !s.is_empty() {
            s
        } else if !s2.is_empty() {
            s2
        } else {
            fallback_serial.to_string()
        }
    };
    DeviceOverview {
        brand: get("ro.product.brand"),
        model,
        odm: get("ro.product.odm.name"),
        android: get("ro.build.version.release"),
        sdk: get("ro.build.version.sdk"),
        abi: get("ro.product.cpu.abi"),
        soc,
        board_id: String::new(),
        kernel: String::new(),
        flash_type: String::new(),
        uptime_secs: None,
        build_id: get("ro.build.display.id"),
        fingerprint: get("ro.build.fingerprint"),
        serial,
        wm_size: parse_display_size(wm_size_out),
        wm_density: parse_density(wm_density_out),
        battery,
    }
}

pub fn parse_uptime_seconds(text: &str) -> Option<u64> {
    text.split_whitespace()
        .next()?
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|v| v as u64)
}

pub fn format_uptime(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    format!("{days}天{hours}時{minutes}分")
}

pub fn flash_type_from_blocks(text: &str) -> &'static str {
    if text.contains("sda") {
        "UFS"
    } else {
        "eMMC"
    }
}

pub fn is_valid_package_name(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= 200
        && pkg.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
        && !pkg.starts_with('.')
        && !pkg.contains("..")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_are_parsed_with_attributes() {
        let text = "List of devices attached\r\nirytbygmtgwk999p       device product:chopin model:M2104K10AC device:chopin transport_id:5\r\nemulator-5554\toffline\r\n\r\n";
        let devs = parse_devices(text);
        assert_eq!(devs.len(), 2);
        assert_eq!(devs[0].serial, "irytbygmtgwk999p");
        assert_eq!(devs[0].state, "device");
        assert_eq!(devs[0].model.as_deref(), Some("M2104K10AC"));
        assert_eq!(devs[0].product.as_deref(), Some("chopin"));
        assert_eq!(devs[0].transport_id.as_deref(), Some("5"));
        assert!(devs[0].is_online());
        assert!(!devs[1].is_online());
    }

    #[test]
    fn getprop_parser_handles_values_with_brackets() {
        let text = "[ro.product.brand]: [Redmi]\n[ro.product.model]: [M2104K10AC]\n[ro.build.fingerprint]: [Redmi/chopin/chopin:13/TP1A.220624.014/V14.0.8.0.TKHCNXM:user/release-keys]\n";
        let p = parse_getprop(text);
        assert_eq!(p.get("ro.product.brand").map(String::as_str), Some("Redmi"));
        assert_eq!(p.get("ro.product.model").map(String::as_str), Some("M2104K10AC"));
        assert!(p.get("ro.build.fingerprint").unwrap().contains("chopin"));
    }

    #[test]
    fn uptime_and_flash_helpers_match_original_home_page() {
        assert_eq!(parse_uptime_seconds("12345.67 234.5\n"), Some(12345));
        assert_eq!(parse_uptime_seconds("bad"), None);
        assert_eq!(format_uptime(90_061), "1天1時1分");
        assert_eq!(format_uptime(59), "0天0時0分");
        assert_eq!(flash_type_from_blocks("sda sda1 mmcblk0"), "UFS");
        assert_eq!(flash_type_from_blocks("mmcblk0p1"), "eMMC");
    }

    #[test]
    fn battery_parser_ignores_max_charging_voltage() {
        let text = "Current Battery Service state:\n  AC powered: false\n  USB powered: true\n  status: 2\n  health: 2\n  present: true\n  level: 87\n  scale: 100\n  voltage: 4321\n  temperature: 300\n  Max charging voltage: 9000\n";
        let b = parse_battery(text);
        assert_eq!(b.level, Some(87));
        assert_eq!(b.voltage_v, Some(4.321));
        assert_eq!(b.temperature_c, Some(30.0));
        assert_eq!(b.status_code, Some(2));
        assert!(b.usb);
        assert!(!b.ac);
        assert_eq!(b.status_text(), "充電中");
    }

    #[test]
    fn wm_override_wins() {
        let size = "Physical size: 1080x2400\nOverride size: 720x1600\n";
        assert_eq!(parse_display_size(size), "720x1600");
        let density = "Physical density: 440\nOverride density: 320\n";
        assert_eq!(parse_density(density), "320");
        assert_eq!(parse_display_size("Physical size: 1080x2400\n"), "1080x2400");
    }

    #[test]
    fn timeout_never_is_preserved_and_labelled() {
        assert_eq!(timeout_label(2_147_483_647), "永不（系統最大值）");
        assert_eq!(timeout_label(30_000), "30.0 秒");
        assert_eq!(timeout_label(90_000), "90.0 秒（1.5 分）");
        assert_eq!(parse_timeout_ms("2147483647"), Some(2_147_483_647));
        assert_eq!(parse_timeout_ms("null"), None);
        assert_eq!(parse_timeout_ms("not-a-number"), None);
        assert_eq!(parse_timeout_ms(""), None);
    }

    #[test]
    fn output_tail_truncation_keeps_valid_utf8_boundaries() {
        // 3-byte characters: len=210000; keep 100001 → naive start=109999 is
        // inside a character (109999 % 3 == 1). Must advance to 110001.
        let mut s = "中".repeat(70_000);
        trim_output_tail(&mut s, 100_001);
        assert_eq!(s.len(), 99_999);
        assert!(s.chars().all(|c| c == '中'));
        assert!(std::str::from_utf8(s.as_bytes()).is_ok());

        let mut ascii = "a".repeat(250_000);
        trim_output_tail(&mut ascii, 100_000);
        assert_eq!(ascii.len(), 100_000);
    }

    #[test]
    fn packages_are_extracted_and_validated() {
        let text = "package:com.android.settings\npackage:com.example.app\n";
        let v = parse_packages(text);
        assert_eq!(v, vec!["com.android.settings", "com.example.app"]);
        assert!(is_valid_package_name("com.example.app"));
        assert!(!is_valid_package_name("com.example; rm -rf /"));
        assert!(!is_valid_package_name(""));
    }
}
