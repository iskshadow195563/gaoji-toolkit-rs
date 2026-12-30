use crate::adb::{detect_adb, resolve_adb_setting, PackageFilter};
use crate::jobs::{job_topic, run_request, ActionKind, Event, Job, Request, RequestTracker, Response};
use crate::model::{timeout_label, trim_output_tail, Device, DeviceOverview, DisplayState, SystemUiState};
use eframe::egui::{self, Color32, RichText};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

const TABS: [(Tab, &str); 10] = [
    (Tab::Overview, "設備概覽"),
    (Tab::Apps, "應用管理"),
    (Tab::Display, "顯示與系統"),
    (Tab::SystemUi, "系統介面"),
    (Tab::Battery, "電池"),
    (Tab::Scripts, "腳本與模擬"),
    (Tab::Screenshot, "截圖"),
    (Tab::Terminal, "ADB 終端"),
    (Tab::Settings, "設定"),
    (Tab::About, "關於"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Overview,
    Apps,
    Display,
    SystemUi,
    Battery,
    Scripts,
    Screenshot,
    Terminal,
    Settings,
    About,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    adb_path: String,
    dark_mode: bool,
    allow_downgrade: bool,
    clear_input: bool,
    clear_output: bool,
    start_page: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            adb_path: String::new(),
            dark_mode: true,
            allow_downgrade: false,
            clear_input: false,
            clear_output: false,
            start_page: 0,
        }
    }
}

fn config_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("GaojiToolkitRust").join("config.json")
    } else {
        std::env::current_dir()
            .unwrap_or_default()
            .join("gaoji-toolkit-config.json")
    }
}

fn load_settings() -> Settings {
    match std::fs::read_to_string(config_path()) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => Settings::default(),
    }
}

fn save_settings(settings: &Settings) -> Result<(), String> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("無法建立設定目錄：{e}"))?;
    }
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| format!("無法寫入設定檔：{e}"))
}

#[derive(Clone)]
struct ConfirmRequest {
    message: String,
    job: Job,
}

/// Prevents an automatic tab load from retrying forever after a failure.
/// A failed auto-load stays latched until the user presses a manual retry
/// button or leaves and re-enters the tab.
#[derive(Clone, Debug, Default)]
struct IconHideSelection {
    volume: bool,
    battery: bool,
    nfc: bool,
    headset: bool,
    cast: bool,
    mobile: bool,
    clock: bool,
    wifi: bool,
    alarm_clock: bool,
    airplane: bool,
    bluetooth: bool,
    location: bool,
}

impl IconHideSelection {
    fn from_blacklist(s: &str) -> Self {
        let tokens: Vec<&str> = s.split(',').map(|t| t.trim()).filter(|t| !t.is_empty()).collect();
        let has = |name: &str| tokens.iter().any(|t| *t == name);
        Self {
            volume: has("volume"), battery: has("battery"), nfc: has("nfc"),
            headset: has("headset"), cast: has("cast"), mobile: has("mobile"),
            clock: has("clock"), wifi: has("wifi"), alarm_clock: has("alarm_clock"),
            airplane: has("airplane"), bluetooth: has("bluetooth"), location: has("location"),
        }
    }

    fn to_blacklist(&self) -> String {
        let mut parts: Vec<&str> = vec!["rotate", "ime"];
        let opts = [
            ("volume", self.volume), ("battery", self.battery), ("clock", self.clock),
            ("mobile", self.mobile), ("wifi", self.wifi), ("alarm_clock", self.alarm_clock),
            ("nfc", self.nfc), ("headset", self.headset), ("airplane", self.airplane),
            ("bluetooth", self.bluetooth), ("location", self.location), ("cast", self.cast),
        ];
        for (name, on) in opts {
            if on { parts.push(name); }
        }
        parts.join(",")
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct RetryLatch {
    failed: bool,
}

impl RetryLatch {
    fn allows_auto(&self) -> bool {
        !self.failed
    }
    fn on_failure(&mut self) {
        self.failed = true;
    }
    fn on_success(&mut self) {
        self.failed = false;
    }
    fn on_manual_retry(&mut self) {
        self.failed = false;
    }
    fn on_enter_tab(&mut self) {
        self.failed = false;
    }
    fn reset(&mut self) {
        self.failed = false;
    }
}

pub struct GaojiApp {
    settings: Settings,
    job_tx: tokio::sync::mpsc::UnboundedSender<Request>,
    ev_rx: Receiver<Response>,
    tracker: RequestTracker,
    pending: usize,
    status: String,
    status_err: bool,
    adb_input: String,
    adb_resolved: Option<String>,
    devices: Vec<Device>,
    devices_loading: bool,
    selected_serial: Option<String>,
    overview_retry: RetryLatch,
    display_retry: RetryLatch,
    packages_retry: RetryLatch,
    tab: Tab,
    overview: Option<DeviceOverview>,
    overview_loading: bool,
    cpu_freqs: Option<Vec<u32>>,
    cpu_loading: bool,
    cpu_table: Option<(u32, Vec<u32>)>,
    cpu_table_loading: bool,
    display: Option<DisplayState>,
    display_loading: bool,
    sysui: Option<SystemUiState>,
    sysui_loading: bool,
    sysui_retry: RetryLatch,
    icon_hide: IconHideSelection,
    sysui_clock_seconds: bool,
    sysui_hide_rotation: bool,
    sysui_pkg_input: String,
    qs_count_input: u32,
    rounded_padding_choice: String,
    size_input: String,
    density_input: String,
    font_input: f32,
    win_anim_input: f32,
    trans_anim_input: f32,
    animator_anim_input: f32,
    timeout_input_ms: Option<u32>,
    package_busy: bool,
    input_busy: bool,
    packages: Vec<String>,
    package_filter: PackageFilter,
    package_search: String,
    packages_loading: bool,
    packages_loaded: bool,
    selected_pkg: Option<String>,
    install_path: String,
    apk_dest_dir: String,
    battery_level_input: u32,
    battery_temp_input: f32,
    battery_stats_active: bool,
    battery_stats_loading: bool,
    battery_stats_interval_s: u32,
    battery_stats_next_secs: u64,
    battery_stats_last_tick: Option<Instant>,
    battery_stats_record_power: bool,
    battery_stats_output: String,
    script_text: String,
    script_output: String,
    script_busy: bool,
    script_delay_ms: u32,
    tap_x: i32,
    tap_y: i32,
    swipe_x1: i32,
    swipe_y1: i32,
    swipe_x2: i32,
    swipe_y2: i32,
    swipe_ms: u32,
    terminal_input: String,
    terminal_output: String,
    terminal_busy: bool,
    screenshot_dest: String,
    screenshot_texture: Option<egui::TextureHandle>,
    screenshot_dims: Option<(u32, u32)>,
    screenshot_loading: bool,
    confirm: Option<ConfirmRequest>,
}

fn spawn_worker(ctx: &egui::Context) -> (tokio::sync::mpsc::UnboundedSender<Request>, Receiver<Response>) {
    let (job_tx, mut job_rx) = tokio::sync::mpsc::unbounded_channel::<Request>();
    let (ev_tx, ev_rx) = std::sync::mpsc::channel::<Response>();
    let egui_ctx = ctx.clone();
    std::thread::Builder::new()
        .name("gaoji-adb-worker".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    eprintln!("無法建立 tokio runtime：{e}");
                    return;
                }
            };
            rt.block_on(async move {
                while let Some(job) = job_rx.recv().await {
                    let tx = ev_tx.clone();
                    let ctx = egui_ctx.clone();
                    tokio::spawn(async move {
                        let resp = run_request(job).await;
                        let _ = tx.send(resp);
                        ctx.request_repaint();
                    });
                }
            });
        })
        .ok();
    (job_tx, ev_rx)
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = [
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
    ];
    for path in candidates {
        let Ok(bytes) = std::fs::read(path) else { continue };
        let mut data = egui::FontData::from_owned(bytes);
        if path.ends_with(".ttc") {
            data.index = 0;
        }
        fonts.font_data.insert("cjk".to_owned(), std::sync::Arc::new(data));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(family).or_default().insert(0, "cjk".to_owned());
        }
        break;
    }
    ctx.set_fonts(fonts);
}

fn kv(ui: &mut egui::Ui, key: &str, value: &str) {
    ui.label(RichText::new(key).weak());
    ui.label(value);
    ui.end_row();
}

impl GaojiApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        let settings = load_settings();
        let initial_tab = TABS
            .get(settings.start_page)
            .map(|(t, _)| *t)
            .unwrap_or(Tab::Overview);
        cc.egui_ctx.set_theme(if settings.dark_mode {
            egui::ThemePreference::Dark
        } else {
            egui::ThemePreference::Light
        });
        let (job_tx, ev_rx) = spawn_worker(&cc.egui_ctx);
        let adb_input = settings.adb_path.clone();
        let adb_resolved = resolve_adb_setting(&adb_input).ok();
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let screenshot_dest = exe_dir.join("screenshots").join("screenshot.png").display().to_string();
        let apk_dest_dir = exe_dir.join("exports").display().to_string();
        let mut app = Self {
            settings,
            job_tx,
            ev_rx,
            tracker: RequestTracker::default(),
            pending: 0,
            status: "就緒".to_string(),
            status_err: false,
            adb_input,
            adb_resolved,
            devices: Vec::new(),
            devices_loading: false,
            selected_serial: None,
            overview_retry: RetryLatch::default(),
            display_retry: RetryLatch::default(),
            packages_retry: RetryLatch::default(),
            tab: initial_tab,
            overview: None,
            overview_loading: false,
            cpu_freqs: None,
            cpu_loading: false,
            cpu_table: None,
            cpu_table_loading: false,
            display: None,
            display_loading: false,
            sysui: None,
            sysui_loading: false,
            sysui_retry: RetryLatch::default(),
            icon_hide: IconHideSelection::default(),
            sysui_clock_seconds: false,
            sysui_hide_rotation: false,
            sysui_pkg_input: String::new(),
            qs_count_input: 5,
            rounded_padding_choice: "默认".to_string(),
            size_input: String::new(),
            density_input: String::new(),
            font_input: 1.0,
            win_anim_input: 1.0,
            trans_anim_input: 1.0,
            animator_anim_input: 1.0,
            timeout_input_ms: None,
            package_busy: false,
            input_busy: false,
            packages: Vec::new(),
            package_filter: PackageFilter::All,
            package_search: String::new(),
            packages_loading: false,
            packages_loaded: false,
            selected_pkg: None,
            install_path: String::new(),
            apk_dest_dir,
            battery_level_input: 80,
            battery_temp_input: 30.0,
            battery_stats_active: false,
            battery_stats_loading: false,
            battery_stats_interval_s: 3,
            battery_stats_next_secs: 0,
            battery_stats_last_tick: None,
            battery_stats_record_power: false,
            battery_stats_output: String::new(),
            script_text: "# 每行一條 adb shell 指令；# 開頭為註解。\ngetprop ro.product.model\nwm size\n".to_string(),
            script_output: String::new(),
            script_busy: false,
            script_delay_ms: 0,
            tap_x: 540,
            tap_y: 1200,
            swipe_x1: 540,
            swipe_y1: 1800,
            swipe_x2: 540,
            swipe_y2: 600,
            swipe_ms: 300,
            terminal_input: String::new(),
            terminal_output: String::new(),
            terminal_busy: false,
            screenshot_dest,
            screenshot_texture: None,
            screenshot_dims: None,
            screenshot_loading: false,
            confirm: None,
        };
        if app.adb_resolved.is_none() {
            app.set_error("找不到 adb.exe，請到「設定」指定 adb 路徑");
        }
        app.refresh_devices();
        app
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_err = false;
    }

    fn set_error(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_err = true;
    }

    fn submit(&mut self, job: Job) {
        let (package_op, other_op) = match &job {
            Job::Shell { kind: ActionKind::Package, .. }
            | Job::ExtractApk { .. }
            | Job::Install { .. } => (true, false),
            Job::Shell { kind: ActionKind::Other, .. } => (false, true),
            _ => (false, false),
        };
        let topic = job_topic(&job);
        let id = self.tracker.issue(topic);
        if self.job_tx.send(Request { id, topic, job }).is_ok() {
            self.pending += 1;
            if package_op {
                self.package_busy = true;
            }
            if other_op {
                self.input_busy = true;
            }
        } else {
            self.set_error("背景工作執行緒已停止");
        }
    }

    fn selected_device_online(&self) -> bool {
        selected_is_online(&self.devices, self.selected_serial.as_deref())
    }

    fn can_operate(&self) -> bool {
        self.adb_resolved.is_some() && self.selected_device_online()
    }

    fn refresh_devices(&mut self) {
        let Some(adb) = self.adb_resolved.clone() else {
            self.devices.clear();
            self.devices_loading = false;
            self.selected_serial = None;
            self.reset_device_data();
            self.tracker.invalidate_all();
            self.set_error("找不到 adb.exe，請到「設定」指定 adb 路徑");
            return;
        };
        self.devices_loading = true;
        self.submit(Job::Devices { adb });
    }

    fn load_overview(&mut self) {
        if !self.can_operate() {
            return;
        }
        let (Some(adb), Some(serial)) = (self.adb_resolved.clone(), self.selected_serial.clone()) else {
            return;
        };
        self.overview_retry.on_manual_retry();
        self.overview_loading = true;
        self.submit(Job::Overview { adb, serial });
    }

    fn load_display(&mut self) {
        if !self.can_operate() {
            return;
        }
        let (Some(adb), Some(serial)) = (self.adb_resolved.clone(), self.selected_serial.clone()) else {
            return;
        };
        self.display_retry.on_manual_retry();
        self.display_loading = true;
        self.submit(Job::Display { adb, serial });
    }

    fn load_sysui(&mut self) {
        if !self.can_operate() { return; }
        let (Some(adb), Some(serial)) = (self.adb_resolved.clone(), self.selected_serial.clone()) else { return; };
        self.sysui_retry.on_manual_retry();
        self.sysui_loading = true;
        self.submit(Job::SystemUi { adb, serial });
    }

    fn load_packages(&mut self) {
        if !self.can_operate() {
            return;
        }
        let (Some(adb), Some(serial)) = (self.adb_resolved.clone(), self.selected_serial.clone()) else {
            return;
        };
        self.packages_retry.on_manual_retry();
        self.packages_loading = true;
        self.packages_loaded = false;
        self.submit(Job::Packages {
            adb,
            serial,
            filter: self.package_filter,
        });
    }

    fn load_cpu_freq(&mut self) {
        if !self.can_operate() {
            return;
        }
        let (Some(adb), Some(serial)) = (self.adb_resolved.clone(), self.selected_serial.clone()) else {
            return;
        };
        self.cpu_loading = true;
        self.cpu_table = None;
        self.submit(Job::Cpu { adb, serial });
    }

    fn load_cpu_table(&mut self, core: u32) {
        if !self.can_operate() {
            return;
        }
        let (Some(adb), Some(serial)) = (self.adb_resolved.clone(), self.selected_serial.clone()) else {
            return;
        };
        self.cpu_table_loading = true;
        self.cpu_table = None;
        self.submit(Job::CpuTable { adb, serial, core });
    }

    fn reset_device_data(&mut self) {
        self.tracker.invalidate_device_topics();
        self.overview = None;
        self.overview_loading = false;
        self.cpu_freqs = None;
        self.cpu_loading = false;
        self.cpu_table = None;
        self.cpu_table_loading = false;
        self.display = None;
        self.display_loading = false;
        self.sysui = None;
        self.sysui_loading = false;
        self.overview_retry.reset();
        self.sysui_retry.reset();
        self.display_retry.reset();
        self.packages_retry.reset();
        self.packages.clear();
        self.packages_loading = false;
        self.packages_loaded = false;
        self.selected_pkg = None;
        self.screenshot_texture = None;
        self.screenshot_dims = None;
        self.screenshot_loading = false;
        self.battery_stats_active = false;
        self.battery_stats_loading = false;
        self.battery_stats_last_tick = None;
        self.battery_stats_output.clear();
        self.package_busy = false;
        self.input_busy = false;
        self.script_busy = false;
        self.script_output.clear();
        self.terminal_busy = false;
        self.terminal_output.clear();
        self.confirm = None;
    }

    fn tick_battery_stats(&mut self, ctx: &egui::Context) {
        if !self.battery_stats_active {
            return;
        }
        if !self.can_operate() {
            self.battery_stats_active = false;
            self.battery_stats_loading = false;
            self.battery_stats_last_tick = None;
            self.battery_stats_output.push_str("裝置已離線，電池統計已停止\n");
            self.set_error("裝置已離線，電池統計已停止");
            return;
        }
        let now = Instant::now();
        if self.battery_stats_last_tick.is_none() {
            self.battery_stats_last_tick = Some(now);
        }
        let interval = self.battery_stats_interval_s.max(1) as u64;
        let due = self
            .battery_stats_last_tick
            .map(|t| now.duration_since(t) >= Duration::from_secs(interval))
            .unwrap_or(false);
        if due && !self.battery_stats_loading {
            self.battery_stats_last_tick = Some(now);
            self.battery_stats_next_secs += interval;
            self.battery_stats_loading = true;
            if let (Some(adb), Some(serial)) = (self.adb_resolved.clone(), self.selected_serial.clone()) {
                self.submit(Job::BatterySample {
                    adb,
                    serial,
                    record_power: self.battery_stats_record_power,
                });
            } else {
                self.battery_stats_loading = false;
                self.battery_stats_active = false;
            }
        }
        ctx.request_repaint_after(Duration::from_millis(200));
    }

    fn maybe_load_tab(&mut self) {
        if !self.can_operate() {
            return;
        }
        match self.tab {
            Tab::Display => {
                if auto_load_needed(self.display.is_some(), self.display_loading, &self.display_retry) {
                    self.load_display();
                }
            }
            Tab::SystemUi => {
                if auto_load_needed(self.sysui.is_some(), self.sysui_loading, &self.sysui_retry) {
                    self.load_sysui();
                }
            }
            Tab::Apps => {
                if auto_load_needed(self.packages_loaded, self.packages_loading, &self.packages_retry) {
                    self.load_packages();
                }
            }
            Tab::Battery => {
                if auto_load_needed(self.overview.is_some(), self.overview_loading, &self.overview_retry) {
                    self.load_overview();
                }
            }
            _ => {}
        }
    }

    fn handle_response(&mut self, ctx: &egui::Context, resp: Response) {
        self.pending = self.pending.saturating_sub(1);
        if !self.tracker.accept(resp.topic, resp.id) {
            return; // stale response from an older request or a previous device
        }
        self.handle_event(ctx, resp.event);
    }

    fn handle_event(&mut self, ctx: &egui::Context, ev: Event) {
        match ev {
            Event::Devices(result) => {
                self.devices_loading = false;
                match result {
                    Ok(devs) => {
                        let old = self.selected_serial.clone();
                        let online: Vec<String> = devs.iter().filter(|d| d.is_online()).map(|d| d.serial.clone()).collect();
                        self.devices = devs;
                        if !old.as_ref().map(|s| online.contains(s)).unwrap_or(false) {
                            self.selected_serial = online.first().cloned();
                        }
                        self.set_status(format!(
                            "偵測到 {} 個裝置（{} 個在線）",
                            self.devices.len(),
                            online.len()
                        ));
                        if self.selected_serial != old {
                            self.reset_device_data();
                            if self.selected_serial.is_some() {
                                self.load_overview();
                            }
                        }
                    }
                    Err(e) => {
                        self.devices.clear();
                        self.selected_serial = None;
                        self.reset_device_data();
                        self.set_error(format!("裝置列表失敗：{e}"));
                    }
                }
            }
            Event::Overview { serial, result } => {
                if self.selected_serial.as_deref() == Some(serial.as_str()) {
                    self.overview_loading = false;
                    match result {
                        Ok(ov) => {
                            self.overview_retry.on_success();
                            self.battery_level_input = ov.battery.level.unwrap_or(80).min(100);
                            self.battery_temp_input = ov.battery.temperature_c.unwrap_or(30.0);
                            self.overview = Some(ov);
                        }
                        Err(e) => {
                            self.overview_retry.on_failure();
                            self.set_error(format!("讀取裝置資訊失敗：{e}"));
                        }
                    }
                }
            }
            Event::Cpu { serial, result } => {
                if self.selected_serial.as_deref() == Some(serial.as_str()) {
                    self.cpu_loading = false;
                    match result {
                        Ok(freqs) => self.cpu_freqs = Some(freqs),
                        Err(e) => {
                            self.cpu_freqs = None;
                            self.set_error(format!("讀取 CPU 頻率失敗：{e}"));
                        }
                    }
                }
            }
            Event::CpuTable { serial, core, result } => {
                if self.selected_serial.as_deref() == Some(serial.as_str()) {
                    self.cpu_table_loading = false;
                    match result {
                        Ok(table) => self.cpu_table = Some((core, table)),
                        Err(e) => {
                            self.cpu_table = None;
                            self.set_error(format!("讀取 CPU{core} 頻率表失敗：{e}"));
                        }
                    }
                }
            }
            Event::Display { serial, result } => {
                if self.selected_serial.as_deref() == Some(serial.as_str()) {
                    self.display_loading = false;
                    match result {
                        Ok(state) => {
                            self.display_retry.on_success();
                            self.size_input = state.wm_size.clone();
                            self.density_input = state.wm_density.clone();
                            self.font_input = state.font_scale;
                            self.win_anim_input = state.window_scale;
                            self.trans_anim_input = state.transition_scale;
                            self.animator_anim_input = state.animator_scale;
                            self.timeout_input_ms = state.screen_timeout_ms;
                            self.display = Some(state);
                        }
                        Err(e) => {
                            self.display_retry.on_failure();
                            self.set_error(format!("讀取顯示設定失敗：{e}"));
                        }
                    }
                }
            }
            Event::SystemUi { serial, result } => {
                if self.selected_serial.as_deref() == Some(serial.as_str()) {
                    self.sysui_loading = false;
                    match result {
                        Ok(state) => {
                            self.sysui_retry.on_success();
                            self.icon_hide = IconHideSelection::from_blacklist(&state.icon_blacklist);
                            self.sysui_clock_seconds = state.clock_seconds;
                            self.sysui_hide_rotation = state.hide_rotation_suggestions;
                            self.sysui = Some(state);
                        }
                        Err(e) => {
                            self.sysui_retry.on_failure();
                            self.set_error(format!("讀取系統介面設定失敗：{e}"));
                        }
                    }
                }
            }
            Event::Packages { serial, filter, result } => {
                if self.selected_serial.as_deref() == Some(serial.as_str()) && filter == self.package_filter {
                    self.packages_loading = false;
                    match result {
                        Ok(pkgs) => {
                            self.packages_retry.on_success();
                            self.packages = pkgs;
                            self.packages_loaded = true;
                            self.selected_pkg = None;
                            self.set_status(format!("已載入 {} 個套件", self.packages.len()));
                        }
                        Err(e) => {
                            self.packages_retry.on_failure();
                            self.set_error(format!("讀取套件清單失敗：{e}"));
                        }
                    }
                }
            }
            Event::BatterySample { serial, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.battery_stats_loading = false;
                let secs = self.battery_stats_next_secs;
                let stamp = format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60);
                match result {
                    Ok(sample) => {
                        let mut line = format!(
                            "{stamp},{},{}",
                            sample.level.map(|v| v.to_string()).unwrap_or_else(|| "N/A".into()),
                            sample.temp_c.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "N/A".into())
                        );
                        if let Some(power) = &sample.power_w {
                            line.push(',');
                            line.push_str(power);
                        }
                        line.push('\n');
                        self.battery_stats_output.push_str(&line);
                    }
                    Err(e) => {
                        self.battery_stats_active = false;
                        self.battery_stats_last_tick = None;
                        self.battery_stats_output.push_str(&format!("{stamp}      設備已斷開\n"));
                        self.set_error(format!("電池統計失敗：{e}（已停止）"));
                    }
                }
            }
            Event::Action { serial, kind, label, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                match result {
                Ok(out) => {
                    let msg = if out.trim().is_empty() { "完成".to_string() } else { out.trim().to_string() };
                    match kind {
                        ActionKind::Terminal => {
                            self.terminal_busy = false;
                            if self.settings.clear_input {
                                self.terminal_input.clear();
                            }
                            self.terminal_output.push_str(&format!("$ {label}\n{msg}\n\n"));
                            if self.terminal_output.len() > 200_000 {
                                trim_output_tail(&mut self.terminal_output, 100_000);
                            }
                        }
                        ActionKind::Package => {
                            self.package_busy = false;
                            self.set_status(format!("{label}：{msg}"));
                            self.load_packages();
                            self.load_overview();
                        }
                        ActionKind::Display => {
                            self.set_status(format!("{label}：完成"));
                            self.load_display();
                            self.load_overview();
                        }
                        ActionKind::Battery => {
                            self.set_status(format!("{label}：{msg}"));
                            self.load_overview();
                        }
                        ActionKind::Other => {
                            self.input_busy = false;
                            self.set_status(format!("{label}：{msg}"));
                        }
                        ActionKind::SystemUi => {
                            self.set_status(format!("{label}：{msg}"));
                            self.load_sysui();
                        }
                    }
                }
                Err(e) => {
                    if kind == ActionKind::Terminal {
                        self.terminal_busy = false;
                        if self.settings.clear_input {
                            self.terminal_input.clear();
                        }
                        self.terminal_output.push_str(&format!("$ {label}\n[錯誤] {e}\n\n"));
                    }
                    if kind == ActionKind::Package {
                        self.package_busy = false;
                    }
                    if kind == ActionKind::Other {
                        self.input_busy = false;
                    }
                    if kind == ActionKind::SystemUi {
                        self.load_sysui();
                    }
                    self.set_error(format!("{label} 失敗：{e}"));
                }
                }
            }
            Event::Install { serial, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.package_busy = false;
                match result {
                    Ok(msg) => {
                        self.set_status(format!("安裝：{msg}"));
                        self.load_packages();
                        self.load_overview();
                    }
                    Err(e) => self.set_error(format!("安裝失敗：{e}")),
                }
            }
            Event::ExtractApk { serial, pkg, dest, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.package_busy = false;
                match result {
                    Ok(msg) => self.set_status(format!("{pkg}：{msg}（{dest}）")),
                    Err(e) => self.set_error(format!("提取 {pkg} 失敗：{e}")),
                }
            }
            Event::Screenshot { serial, dest, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.screenshot_loading = false;
                match result {
                    Ok((w, h, rgba)) => {
                        let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                        let tex = ctx.load_texture("gaoji_screenshot", image, egui::TextureOptions::LINEAR);
                        self.screenshot_texture = Some(tex);
                        self.screenshot_dims = Some((w, h));
                        self.set_status(format!("截圖已儲存：{dest}（{w}×{h}）"));
                    }
                    Err(e) => self.set_error(format!("截圖失敗：{e}")),
                }
            }
            Event::Script { serial, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.script_busy = false;
                match result {
                    Ok(log) => {
                        self.script_output.push_str(&log);
                        self.script_output.push('\n');
                        self.set_status("腳本執行完成");
                    }
                    Err(log_or_err) => {
                        self.script_output.push_str(&log_or_err);
                        self.script_output.push_str("\n\n");
                        self.set_error("腳本執行失敗（詳見輸出）");
                    }
                }
                if self.script_output.len() > 400_000 {
                    trim_output_tail(&mut self.script_output, 200_000);
                }
            }
            Event::Reboot { serial, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                match result {
                    Ok(msg) => self.set_status(msg),
                    Err(e) => self.set_error(format!("重啟指令失敗：{e}")),
                }
            }
        }
    }

    fn top_panel(&mut self, ctx: &egui::Context) {
        let mut chosen = self.selected_serial.clone();
        let mut refresh = false;
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("搞機工具箱").size(20.0).strong());
                ui.label(RichText::new("Rust 非同步重製版").weak());
                ui.separator();
                ui.label("裝置：");
                let selected_text = match &self.selected_serial {
                    Some(s) => self
                        .devices
                        .iter()
                        .find(|d| &d.serial == s && d.is_online())
                        .map(|d| format!("{}　{}", d.display_model(), d.serial))
                        .unwrap_or_else(|| "未連接裝置".to_string()),
                    None => "未連接裝置".to_string(),
                };
                egui::ComboBox::from_id_salt("device_selector")
                    .selected_text(selected_text)
                    .width(320.0)
                    .show_ui(ui, |ui| {
                        let mut any = false;
                        for d in self.devices.iter().filter(|d| d.is_online()) {
                            any = true;
                            let label = format!("{} [{}] 在線", d.display_model(), d.serial);
                            ui.selectable_value(&mut chosen, Some(d.serial.clone()), label);
                        }
                        if !any {
                            ui.label("（沒有在線裝置）");
                        }
                    });
                if ui.button("重新整理").clicked() {
                    refresh = true;
                }
                if self.devices_loading {
                    ui.spinner();
                }
            });
            ui.add_space(6.0);
        });
        if chosen != self.selected_serial {
            self.selected_serial = chosen;
            self.reset_device_data();
            if self.selected_serial.is_some() {
                self.load_overview();
            }
        }
        if refresh {
            self.refresh_devices();
        }
    }

    fn nav_panel(&mut self, ctx: &egui::Context) {
        let mut new_tab = self.tab;
        egui::SidePanel::left("nav_panel")
            .resizable(false)
            .default_width(172.0)
            .show(ctx, |ui| {
                ui.add_space(12.0);
                for (tab, label) in TABS {
                    let selected = self.tab == tab;
                    let resp = ui.add_sized(
                        [144.0, 34.0],
                        egui::SelectableLabel::new(selected, RichText::new(label).size(15.0)),
                    );
                    if resp.clicked() {
                        new_tab = tab;
                    }
                }
                ui.add_space(12.0);
                ui.separator();
                ui.label(RichText::new("非同步 adb 引擎").small().weak());
                ui.label(RichText::new("沒有 cmd.exe 包裝、沒有常駐輪詢").small().weak());
            });
        if new_tab != self.tab {
            self.tab = new_tab;
            match new_tab {
                Tab::Display => self.display_retry.on_enter_tab(),
                Tab::SystemUi => self.sysui_retry.on_enter_tab(),
                Tab::Apps => self.packages_retry.on_enter_tab(),
                Tab::Battery => self.overview_retry.on_enter_tab(),
                _ => {}
            }
            self.maybe_load_tab();
        }
    }

    fn central_panel(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Overview => self.ui_overview(ui),
            Tab::Apps => self.ui_apps(ui),
            Tab::Display => self.ui_display(ui),
            Tab::SystemUi => self.ui_systemui(ui),
            Tab::Battery => self.ui_battery(ui),
            Tab::Scripts => self.ui_scripts(ui),
            Tab::Screenshot => self.ui_screenshot(ui),
            Tab::Terminal => self.ui_terminal(ui),
            Tab::Settings => self.ui_settings(ctx, ui),
            Tab::About => self.ui_about(ui),
        });
    }

    fn status_panel(&mut self, ctx: &egui::Context) {
        let status_text = if self.status.is_empty() {
            "就緒".to_string()
        } else {
            self.status.clone()
        };
        let color = if self.status_err {
            Color32::from_rgb(255, 120, 120)
        } else {
            ctx.style().visuals.weak_text_color()
        };
        let adb_text = match &self.adb_resolved {
            Some(p) => format!("adb: {p}"),
            None => "adb: 未找到".to_string(),
        };
        let pending = self.pending;
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.add_space(2.0);
            // Row 1: full result message on its own line; truncated with ellipsis
            // and the complete text available as a hover tooltip.
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(RichText::new(&status_text).color(color)).truncate(),
                )
                .on_hover_text(&status_text);
            });
            // Row 2: adb path on the left, pending count on the right; never overlap.
            ui.horizontal(|ui| {
                let reserved = 104.0;
                let avail = (ui.available_width() - reserved).max(80.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(avail, 16.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(&adb_text).small().weak()).truncate(),
                        )
                        .on_hover_text(&adb_text);
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("背景工作 {pending}")).small());
                });
            });
            ui.add_space(2.0);
        });
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let req = self.confirm.clone();
        if let Some(req) = req {
            let mut do_confirm = false;
            let mut do_cancel = false;
            egui::Window::new("請確認")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(&req.message);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("確定").clicked() {
                            do_confirm = true;
                        }
                        if ui.button("取消").clicked() {
                            do_cancel = true;
                        }
                    });
                });
            if do_confirm {
                self.confirm = None;
                self.submit(req.job);
            } else if do_cancel {
                self.confirm = None;
            }
        }
    }

    fn ui_overview(&mut self, ui: &mut egui::Ui) {
        let mut refresh = false;
        let mut load_cpu = false;
        let mut core_click: Option<u32> = None;
        ui.horizontal(|ui| {
            ui.heading("設備概覽");
            if ui.button("重新整理").clicked() {
                refresh = true;
            }
            if self.overview_loading {
                ui.spinner();
            }
        });
        if refresh {
            self.load_overview();
        }
        ui.add_space(8.0);
        let ov = self.overview.clone();
        let Some(ov) = ov else {
            if self.selected_serial.is_none() {
                ui.label("尚未連接 Android 裝置。請開啟 USB 偵錯並接上傳輸線，再按右上角「重新整理」。");
            } else if self.overview_loading {
                ui.label("正在讀取裝置資訊…");
            } else {
                ui.label("尚未取得裝置資訊，請按「重新整理」。");
            }
            return;
        };

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::Grid::new("overview_grid")
                .num_columns(2)
                .spacing([28.0, 8.0])
                .striped(true)
                .show(ui, |ui| {
                    kv(ui, "品牌", if ov.brand.is_empty() { "未知" } else { &ov.brand });
                    kv(ui, "型號", if ov.model.is_empty() { "未知" } else { &ov.model });
                    kv(ui, "Android", &format!("{}（API {}）", ov.android, ov.sdk));
                    kv(ui, "CPU ABI", if ov.abi.is_empty() { "未知" } else { &ov.abi });
                    kv(ui, "SoC／平台", if ov.soc.is_empty() { "未知" } else { &ov.soc });
                    kv(ui, "螢幕解析度", if ov.wm_size.is_empty() { "未知" } else { &ov.wm_size });
                    kv(ui, "顯示密度", &format!("{} dpi", ov.wm_density));
                    kv(ui, "序列號", if ov.serial.is_empty() { "未知" } else { &ov.serial });
                    kv(ui, "建置編號", if ov.build_id.is_empty() { "未知" } else { &ov.build_id });
                    let battery_text = format!(
                        "{}%（{}，{}）  {:.1}°C  {:.2}V",
                        ov.battery.level.map(|v| v.to_string()).unwrap_or_else(|| "?".into()),
                        ov.battery.status_text(),
                        ov.battery.power_text(),
                        ov.battery.temperature_c.unwrap_or(0.0),
                        ov.battery.voltage_v.unwrap_or(0.0)
                    );
                    kv(ui, "電池", &battery_text);
                    ui.label(RichText::new("Fingerprint").weak());
                    ui.horizontal_wrapped(|ui| {
                        ui.monospace(if ov.fingerprint.is_empty() { "未知" } else { &ov.fingerprint });
                    });
                    ui.end_row();
                });
        });

        ui.add_space(12.0);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("CPU 頻率（按需讀取，不常駐輪詢）").strong());
            if ui
                .add_enabled(self.can_operate(), egui::Button::new("讀取 CPU 頻率"))
                .clicked()
            {
                load_cpu = true;
            }
            if self.cpu_loading {
                ui.spinner();
            }
            if self.cpu_table_loading {
                ui.label("讀取頻率表…");
            }
        });
        if let Some(freqs) = self.cpu_freqs.clone() {
            ui.horizontal_wrapped(|ui| {
                for (i, f) in freqs.iter().enumerate() {
                    if ui
                        .add(egui::Button::new(format!("CPU{i}: {f} MHz")))
                        .clicked()
                    {
                        core_click = Some(i as u32);
                    }
                }
            });
            if let Some((core, table)) = &self.cpu_table {
                let list = table
                    .iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join(" / ");
                ui.label(format!("CPU{core} 可用頻率 (MHz)：{list}"));
            }
        } else {
            ui.label("按「讀取 CPU 頻率」顯示各核心目前頻率；點擊核心按鈕可查看可用頻率表。");
        }
        if load_cpu {
            self.load_cpu_freq();
        }
        if let Some(core) = core_click {
            self.load_cpu_table(core);
        }

        ui.add_space(12.0);
        ui.label(RichText::new("快速操作").strong());
        ui.horizontal_wrapped(|ui| {
            let can = self.can_operate();
            if ui.add_enabled(can, egui::Button::new("重啟系統")).clicked() {
                self.ask_reboot("確定要重啟手機嗎？", "");
            }
            if ui.add_enabled(can, egui::Button::new("重啟到 Bootloader")).clicked() {
                self.ask_reboot("確定要重啟到 Bootloader 嗎？", "bootloader");
            }
            if ui.add_enabled(can, egui::Button::new("重啟到 Recovery")).clicked() {
                self.ask_reboot("確定要重啟到 Recovery 嗎？", "recovery");
            }
            if ui.add_enabled(can, egui::Button::new("重啟到 EDL（9008）")).clicked() {
                self.ask_reboot("確定要重啟到 EDL（9008）模式嗎？僅部分機型支援。", "edl");
            }
            if ui.add_enabled(can, egui::Button::new("關機")).clicked() {
                self.ask_reboot("確定要關機嗎？", "-p");
            }
        });
    }

    fn ask_reboot(&mut self, message: &str, mode: &str) {
        let (Some(adb), Some(serial)) = (self.adb_resolved.clone(), self.selected_serial.clone()) else {
            return;
        };
        self.confirm = Some(ConfirmRequest {
            message: message.to_string(),
            job: Job::Reboot {
                adb,
                serial,
                mode: mode.to_string(),
            },
        });
    }

    fn ui_apps(&mut self, ui: &mut egui::Ui) {
        let serial_opt = self.selected_serial.clone();
        let adb_opt = self.adb_resolved.clone();
        let mut reload = false;
        let mut action: Option<Job> = None;
        let mut confirm_req: Option<ConfirmRequest> = None;
        let mut install_clicked = false;

        ui.heading("應用管理");
        if !self.can_operate() || serial_opt.is_none() || adb_opt.is_none() {
            ui.label("請先連接在線裝置，或到「設定」確認 adb 路徑有效。");
            return;
        }
        let locked = self.package_busy || self.packages_loading || self.confirm.is_some();
        if self.package_busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("套件操作執行中，完成前按鈕已停用…");
            });
        }
        ui.add_space(4.0);
        let mut filter = self.package_filter;
        let search_lower = self.package_search.to_lowercase();
        let count = self
            .packages
            .iter()
            .filter(|p| search_lower.is_empty() || p.to_lowercase().contains(&search_lower))
            .count();
        ui.horizontal(|ui| {
            ui.label("清單：");
            egui::ComboBox::from_id_salt("pkg_filter")
                .selected_text(filter.label())
                .width(120.0)
                .show_ui(ui, |ui| {
                    for f in [PackageFilter::All, PackageFilter::User, PackageFilter::System, PackageFilter::Disabled] {
                        ui.selectable_value(&mut filter, f, f.label());
                    }
                });
            if ui.button("重新載入").clicked() {
                reload = true;
            }
            ui.add(egui::TextEdit::singleline(&mut self.package_search).hint_text("搜尋套件名稱…").desired_width(260.0));
            if self.packages_loading {
                ui.spinner();
            }
            ui.label(format!("{count} 個"));
        });
        if filter != self.package_filter {
            self.package_filter = filter;
            self.selected_pkg = None;
            self.packages_loaded = false;
            self.packages.clear();
            self.load_packages();
        } else if reload {
            self.load_packages();
        }

        let search_lower = self.package_search.to_lowercase();
        let filtered: Vec<String> = self
            .packages
            .iter()
            .filter(|p| search_lower.is_empty() || p.to_lowercase().contains(&search_lower))
            .cloned()
            .collect();
        let mut chosen = self.selected_pkg.clone();

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(380.0, 430.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("pkg_list_scroll")
                        .max_height(430.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for p in &filtered {
                                if ui.selectable_label(chosen.as_deref() == Some(p.as_str()), p).clicked() {
                                    chosen = Some(p.clone());
                                }
                            }
                            if filtered.is_empty() && !self.packages_loading {
                                ui.label("（沒有符合的套件）");
                            }
                        });
                },
            );
            ui.separator();
            ui.vertical(|ui| {
                ui.set_min_width(360.0);
                if let Some(pkg) = &chosen {
                    ui.label(RichText::new("已選取套件").weak());
                    ui.label(RichText::new(pkg).size(16.0).strong());
                    ui.add_space(6.0);
                    if ui.add_enabled(!locked, egui::Button::new("啟動（開啟主畫面）")).clicked() {
                        if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                            action = Some(Job::Shell {
                                adb,
                                serial: s,
                                cmd: format!("monkey -p {pkg} -c android.intent.category.LAUNCHER 1"),
                                kind: ActionKind::Package,
                                label: format!("啟動 {pkg}"),
                            });
                        }
                    }
                    if ui.add_enabled(!locked, egui::Button::new("強制停止")).clicked() {
                        if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                            action = Some(Job::Shell {
                                adb,
                                serial: s,
                                cmd: format!("am force-stop {pkg}"),
                                kind: ActionKind::Package,
                                label: format!("強制停止 {pkg}"),
                            });
                        }
                    }
                    if ui.add_enabled(!locked, egui::Button::new("啟用")).clicked() {
                        if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                            action = Some(Job::Shell {
                                adb,
                                serial: s,
                                cmd: format!("pm enable {pkg}"),
                                kind: ActionKind::Package,
                                label: format!("啟用 {pkg}"),
                            });
                        }
                    }
                    if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                        if ui.add_enabled(!locked, egui::Button::new("停用")).clicked() {
                            confirm_req = Some(ConfirmRequest {
                                message: format!("確定要停用 {pkg} 嗎？（可用「啟用」還原）"),
                                job: Job::Shell {
                                    adb: adb.clone(),
                                    serial: s.clone(),
                                    cmd: format!("pm disable-user --user 0 {pkg}"),
                                    kind: ActionKind::Package,
                                    label: format!("停用 {pkg}"),
                                },
                            });
                        }
                        if ui.add_enabled(!locked, egui::Button::new("清除資料")).clicked() {
                            confirm_req = Some(ConfirmRequest {
                                message: format!("確定要清除 {pkg} 的所有資料嗎？此動作無法復原。"),
                                job: Job::Shell {
                                    adb: adb.clone(),
                                    serial: s.clone(),
                                    cmd: format!("pm clear {pkg}"),
                                    kind: ActionKind::Package,
                                    label: format!("清除資料 {pkg}"),
                                },
                            });
                        }
                        if ui.add_enabled(!locked, egui::Button::new("解除安裝（目前使用者）")).clicked() {
                            confirm_req = Some(ConfirmRequest {
                                message: format!("確定要為目前使用者移除 {pkg} 嗎？（系統套件可用 pm install-existing 還原）"),
                                job: Job::Shell {
                                    adb: adb.clone(),
                                    serial: s.clone(),
                                    cmd: format!("pm uninstall --user 0 {pkg}"),
                                    kind: ActionKind::Package,
                                    label: format!("解除安裝(使用者) {pkg}"),
                                },
                            });
                        }
                        if ui.add_enabled(!locked, egui::Button::new("解除安裝（完全）")).clicked() {
                            confirm_req = Some(ConfirmRequest {
                                message: format!("確定要完全解除安裝 {pkg} 嗎？此動作無法復原。"),
                                job: Job::Shell {
                                    adb: adb.clone(),
                                    serial: s.clone(),
                                    cmd: format!("pm uninstall {pkg}"),
                                    kind: ActionKind::Package,
                                    label: format!("完全解除安裝 {pkg}"),
                                },
                            });
                        }
                        if ui.add_enabled(!locked, egui::Button::new("提取 APK")).clicked() {
                            action = Some(Job::ExtractApk {
                                adb,
                                serial: s,
                                pkg: pkg.clone(),
                                dest_dir: self.apk_dest_dir.clone(),
                            });
                        }
                    }
                } else {
                    ui.label("從左邊選擇一個套件。");
                }
            });
        });
        if chosen != self.selected_pkg {
            self.selected_pkg = chosen;
        }

        ui.add_space(10.0);
        ui.separator();
        ui.label(RichText::new("安裝 APK").strong());
        let install_ready = adb_opt.is_some() && serial_opt.is_some() && !self.install_path.trim().is_empty() && !locked;
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.install_path)
                    .hint_text("APK 完整路徑，例如 D:\\apk\\app.apk")
                    .desired_width(560.0),
            );
            if ui.add_enabled(install_ready, egui::Button::new("安裝")).clicked() {
                install_clicked = true;
            }
        });
        if install_clicked {
            if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                self.submit(Job::Install {
                    adb,
                    serial: s,
                    path: self.install_path.trim().to_string(),
                    downgrade: self.settings.allow_downgrade,
                });
            }
        }
        if let Some(j) = action {
            self.submit(j);
        }
        if let Some(c) = confirm_req {
            self.confirm = Some(c);
        }
    }

    fn ui_display(&mut self, ui: &mut egui::Ui) {
        let serial_opt = self.selected_serial.clone();
        let adb_opt = self.adb_resolved.clone();
        let can = self.can_operate();
        let mut reload = false;
        let mut action: Option<Job> = None;
        let mut confirm_req: Option<ConfirmRequest> = None;

        ui.horizontal(|ui| {
            ui.heading("顯示與系統");
            if ui.button("重新讀取").clicked() {
                reload = true;
            }
            if self.display_loading {
                ui.spinner();
            }
        });
        if reload {
            self.load_display();
        }
        if !can || serial_opt.is_none() || adb_opt.is_none() {
            ui.label("請先連接在線裝置，或到「設定」確認 adb 路徑有效。");
            return;
        }
        ui.add_space(6.0);
        let Some(st) = self.display.clone() else {
            ui.label("尚未成功讀取顯示設定；為避免誤寫，套用表單已停用。請按「重新讀取」取得目前值。");
            return;
        };
        egui::Frame::group(ui.style()).show(ui, |ui| {
            egui::Grid::new("display_now")
                .num_columns(2)
                .spacing([24.0, 6.0])
                .striped(true)
                .show(ui, |ui| {
                    kv(ui, "目前解析度", &st.wm_size);
                    kv(ui, "目前密度", &format!("{} dpi", st.wm_density));
                    kv(ui, "字體縮放", &format!("{:.2}x", st.font_scale));
                    kv(ui, "視窗動畫", &format!("{:.2}x", st.window_scale));
                    kv(ui, "過渡動畫", &format!("{:.2}x", st.transition_scale));
                    kv(ui, "Animator 時長", &format!("{:.2}x", st.animator_scale));
                    let timeout_text = st
                        .screen_timeout_ms
                        .map(timeout_label)
                        .unwrap_or_else(|| "未知（無法解析）".to_string());
                    kv(ui, "螢幕逾時", &timeout_text);
                });
        });

        ui.add_space(12.0);
        ui.label(RichText::new("解析度").strong());
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.size_input).hint_text("例如 1080x2400").desired_width(160.0));
            let apply_ok = valid_size(self.size_input.trim());
            if ui.add_enabled(apply_ok, egui::Button::new("套用尺寸")).clicked() {
                if let Some(job) = make_shell(adb_opt.clone(), serial_opt.clone(), format!("wm size {}", self.size_input.trim()), ActionKind::Display, "套用解析度") {
                    confirm_req = Some(ConfirmRequest {
                        message: format!("確定要把解析度改為 {} 嗎？（可用「重置尺寸」還原）", self.size_input.trim()),
                        job,
                    });
                }
            }
            if ui.button("重置尺寸").clicked() {
                if let Some(job) = make_shell(adb_opt.clone(), serial_opt.clone(), "wm size reset".to_string(), ActionKind::Display, "重置解析度") {
                    confirm_req = Some(ConfirmRequest { message: "確定要重置解析度為預設值嗎？".to_string(), job });
                }
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new("顯示密度 (DPI)").strong());
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.density_input).hint_text("例如 440").desired_width(120.0));
            let apply_ok = self.density_input.trim().parse::<u32>().is_ok();
            if ui.add_enabled(apply_ok, egui::Button::new("套用密度")).clicked() {
                if let Some(job) = make_shell(adb_opt.clone(), serial_opt.clone(), format!("wm density {}", self.density_input.trim()), ActionKind::Display, "套用顯示密度") {
                    confirm_req = Some(ConfirmRequest { message: format!("確定要把顯示密度改為 {} dpi 嗎？（可用「重置密度」還原）", self.density_input.trim()), job });
                }
            }
            if ui.button("重置密度").clicked() {
                if let Some(job) = make_shell(adb_opt.clone(), serial_opt.clone(), "wm density reset".to_string(), ActionKind::Display, "重置顯示密度") {
                    confirm_req = Some(ConfirmRequest { message: "確定要重置顯示密度為預設值嗎？".to_string(), job });
                }
            }
        });

        ui.add_space(10.0);
        ui.separator();
        ui.label(RichText::new("字體與動畫").strong());
        ui.horizontal(|ui| {
            ui.label("字體縮放");
            ui.add(egui::DragValue::new(&mut self.font_input).speed(0.05).range(0.5..=2.0));
            if ui.button("套用").clicked() {
                if let Some(job) = make_shell(adb_opt.clone(), serial_opt.clone(), format!("settings put system font_scale {:.2}", self.font_input), ActionKind::Display, "套用字體縮放") {
                    action = Some(job);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("視窗動畫");
            ui.add(egui::DragValue::new(&mut self.win_anim_input).speed(0.05).range(0.0..=3.0));
            ui.label("過渡動畫");
            ui.add(egui::DragValue::new(&mut self.trans_anim_input).speed(0.05).range(0.0..=3.0));
            ui.label("Animator");
            ui.add(egui::DragValue::new(&mut self.animator_anim_input).speed(0.05).range(0.0..=3.0));
            if ui.button("套用動畫縮放").clicked() {
                let cmd = format!(
                    "settings put global window_animation_scale {:.2}; settings put global transition_animation_scale {:.2}; settings put global animator_duration_scale {:.2}",
                    self.win_anim_input, self.trans_anim_input, self.animator_anim_input
                );
                if let Some(job) = make_shell(adb_opt.clone(), serial_opt.clone(), cmd, ActionKind::Display, "套用動畫縮放") {
                    action = Some(job);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("螢幕逾時（毫秒）");
            if let Some(ms) = self.timeout_input_ms.as_mut() {
                ui.add(
                    egui::DragValue::new(ms)
                        .speed(1000)
                        .range(15_000..=2_147_483_647),
                );
                if ui.button("設為永不").clicked() {
                    *ms = 2_147_483_647;
                }
                ui.label(RichText::new(timeout_label(*ms)).weak());
                if ui.button("套用逾時").clicked() {
                    let value = *ms;
                    if let Some(job) = make_shell(
                        adb_opt.clone(),
                        serial_opt.clone(),
                        format!("settings put system screen_off_timeout {value}"),
                        ActionKind::Display,
                        "套用螢幕逾時",
                    ) {
                        action = Some(job);
                    }
                }
            } else {
                ui.label("未知（無法解析，已停用套用）");
            }
        });

        if let Some(j) = action {
            self.submit(j);
        }
        if let Some(c) = confirm_req {
            self.confirm = Some(c);
        }
    }

    fn ui_systemui(&mut self, ui: &mut egui::Ui) {
        let serial_opt = self.selected_serial.clone();
        let adb_opt = self.adb_resolved.clone();
        let can = self.can_operate();
        let mut reload = false;
        let mut action: Option<Job> = None;

        ui.horizontal(|ui| {
            ui.heading("系統介面");
            if ui.button("重新讀取").clicked() {
                reload = true;
            }
            if self.sysui_loading {
                ui.spinner();
            }
        });
        if reload {
            self.load_sysui();
        }
        if !can || serial_opt.is_none() || adb_opt.is_none() {
            ui.label("請先連接在線裝置，或到「設定」確認 adb 路徑有效。");
            return;
        }
        if self.sysui.is_none() {
            ui.label("尚未成功讀取系統介面設定；為避免誤寫，套用表單已停用。請按「重新讀取」取得目前值。");
            return;
        }
        ui.add_space(4.0);
        ui.label(RichText::new("隱藏狀態欄圖示（勾選表示隱藏）").strong());
        let mut sel = self.icon_hide.clone();
        let mut clock = self.sysui_clock_seconds;
        let mut hide_rot = self.sysui_hide_rotation;
        egui::Grid::new("icon_hide_grid")
            .num_columns(4)
            .spacing([18.0, 6.0])
            .show(ui, |ui| {
                ui.checkbox(&mut sel.volume, "声音");
                ui.checkbox(&mut sel.battery, "电池");
                ui.checkbox(&mut sel.clock, "时间");
                ui.end_row();
                ui.checkbox(&mut sel.mobile, "信号");
                ui.checkbox(&mut sel.wifi, "无线");
                ui.checkbox(&mut sel.alarm_clock, "闹钟");
                ui.end_row();
                ui.checkbox(&mut sel.nfc, "NFC");
                ui.checkbox(&mut sel.headset, "耳机");
                ui.checkbox(&mut sel.cast, "投射");
                ui.end_row();
                ui.checkbox(&mut sel.airplane, "飞行");
                ui.checkbox(&mut sel.bluetooth, "蓝牙");
                ui.checkbox(&mut sel.location, "定位");
                ui.end_row();
                ui.checkbox(&mut clock, "显秒");
                ui.checkbox(&mut hide_rot, "隐藏左下角旋转提示");
                ui.end_row();
            });
        self.icon_hide = sel.clone();
        self.sysui_clock_seconds = clock;
        self.sysui_hide_rotation = hide_rot;
        ui.horizontal(|ui| {
            if ui.button("隐藏").clicked() {
                let cmd = format!(
                    "settings put secure clock_seconds {}; settings put secure show_rotation_suggestions {}; settings put secure icon_blacklist {}",
                    if clock { 1 } else { 0 },
                    if hide_rot { 0 } else { 1 },
                    sel.to_blacklist()
                );
                if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                    action = Some(Job::Shell {
                        adb,
                        serial: s,
                        cmd,
                        kind: ActionKind::SystemUi,
                        label: "套用狀態欄圖示設定".to_string(),
                    });
                }
            }
        });

        ui.add_space(10.0);
        ui.separator();
        ui.label(RichText::new("沉浸模式（policy_control）").strong());
        ui.horizontal(|ui| {
            ui.label("套用套件（留空＝全部）");
            ui.add(
                egui::TextEdit::singleline(&mut self.sysui_pkg_input)
                    .hint_text("com.android.settings 或留空")
                    .desired_width(360.0),
            );
        });
        let pkg = self.sysui_pkg_input.trim().to_string();
        ui.horizontal_wrapped(|ui| {
            let mut send = |ui: &mut egui::Ui, label: &str, cmd: String| {
                if ui.button(label).clicked() {
                    if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                        action = Some(Job::Shell {
                            adb,
                            serial: s,
                            cmd,
                            kind: ActionKind::SystemUi,
                            label: label.to_string(),
                        });
                    }
                }
            };
            let suffix = if pkg.is_empty() { "*".to_string() } else { pkg.clone() };
            send(ui, "沉浸导航栏", format!("settings put global policy_control immersive.navigation={suffix}"));
            send(ui, "沉浸状态栏", format!("settings put global policy_control immersive.status={suffix}"));
            send(ui, "同时沉浸", format!("settings put global policy_control immersive.full={suffix}"));
            send(ui, "全部恢复", "settings put global policy_control immersive.full=null".to_string());
        });

        ui.add_space(10.0);
        ui.separator();
        ui.label(RichText::new("快捷設定圖示數量（sysui_qqs_count）").strong());
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut self.qs_count_input).range(3..=9));
            if ui.button("套用").clicked() {
                if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                    action = Some(Job::Shell {
                        adb,
                        serial: s,
                        cmd: format!("settings put secure sysui_qqs_count {}", self.qs_count_input),
                        kind: ActionKind::SystemUi,
                        label: "套用快捷設定圖示數量".to_string(),
                    });
                }
            }
            if ui.button("恢復預設").clicked() {
                if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                    action = Some(Job::Shell {
                        adb,
                        serial: s,
                        cmd: "settings delete secure sysui_qqs_count".to_string(),
                        kind: ActionKind::SystemUi,
                        label: "恢復快捷設定圖示數量".to_string(),
                    });
                }
            }
        });

        ui.add_space(10.0);
        ui.separator();
        ui.label(RichText::new("圓角內容邊距（sysui_rounded_content_padding）").strong());
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("rounded_padding")
                .selected_text(self.rounded_padding_choice.clone())
                .width(110.0)
                .show_ui(ui, |ui| {
                    for opt in ["默认", "0", "5dp", "10dp", "15dp", "20dp", "30dp"] {
                        ui.selectable_value(&mut self.rounded_padding_choice, opt.to_string(), opt);
                    }
                });
            if ui.button("套用").clicked() {
                let cmd = if self.rounded_padding_choice == "默认" {
                    "settings delete secure sysui_rounded_content_padding".to_string()
                } else {
                    format!(
                        "settings put secure sysui_rounded_content_padding {}",
                        self.rounded_padding_choice.trim_end_matches("dp")
                    )
                };
                if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                    action = Some(Job::Shell {
                        adb,
                        serial: s,
                        cmd,
                        kind: ActionKind::SystemUi,
                        label: "套用圓角內容邊距".to_string(),
                    });
                }
            }
        });

        ui.add_space(10.0);
        ui.separator();
        if ui.button("去除 WiFi 的 x 或 ！").clicked() {
            if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                action = Some(Job::Shell {
                    adb,
                    serial: s,
                    cmd: "settings put global captive_portal_http_url \"http://connect.rom.miui.com/generate_204\"; settings put global captive_portal_https_url \"https://connect.rom.miui.com/generate_204\"; settings put global time_zone Asia/Shanghai; settings put global ntp_server ntp1.aliyun.com".to_string(),
                    kind: ActionKind::SystemUi,
                    label: "去除 WiFi 的 x 或 ！".to_string(),
                });
            }
        }
        if let Some(j) = action {
            self.submit(j);
        }
    }

    fn ui_battery(&mut self, ui: &mut egui::Ui) {
        let serial_opt = self.selected_serial.clone();
        let adb_opt = self.adb_resolved.clone();
        let mut refresh = false;
        let mut action: Option<Job> = None;
        let mut confirm_req: Option<ConfirmRequest> = None;
        ui.horizontal(|ui| {
            ui.heading("電池");
            if ui.button("重新讀取").clicked() {
                refresh = true;
            }
            if self.overview_loading {
                ui.spinner();
            }
        });
        if refresh {
            self.load_overview();
        }
        if !self.can_operate() || serial_opt.is_none() || adb_opt.is_none() {
            ui.label("請先連接在線裝置，或到「設定」確認 adb 路徑有效。");
            return;
        }
        let bat = self.overview.as_ref().map(|o| o.battery.clone()).unwrap_or_default();
        egui::Frame::group(ui.style()).show(ui, |ui| {
            egui::Grid::new("battery_grid")
                .num_columns(2)
                .spacing([24.0, 6.0])
                .striped(true)
                .show(ui, |ui| {
                    kv(ui, "電量", &format!("{}%", bat.level.map(|v| v.to_string()).unwrap_or_else(|| "?".into())));
                    kv(ui, "狀態", &bat.status_text());
                    kv(ui, "電源", &bat.power_text());
                    kv(ui, "溫度", &format!("{:.1}°C", bat.temperature_c.unwrap_or(0.0)));
                    kv(ui, "電壓", &format!("{:.2}V", bat.voltage_v.unwrap_or(0.0)));
                });
        });
        ui.add_space(10.0);
        ui.label(RichText::new("模擬設定（可用「重置」還原）").strong());
        ui.horizontal(|ui| {
            ui.label("電量");
            ui.add(egui::DragValue::new(&mut self.battery_level_input).range(0..=100));
            if ui.button("套用電量").clicked() {
                if let Some(job) = make_shell(adb_opt.clone(), serial_opt.clone(), format!("dumpsys battery set level {}", self.battery_level_input), ActionKind::Battery, "模擬電量") {
                    action = Some(job);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("溫度 (°C)");
            ui.add(egui::DragValue::new(&mut self.battery_temp_input).speed(0.5).range(-20.0..=80.0));
            if ui.button("套用溫度").clicked() {
                let tenths = (self.battery_temp_input * 10.0).round() as i32;
                if let Some(job) = make_shell(adb_opt.clone(), serial_opt.clone(), format!("dumpsys battery set temp {tenths}"), ActionKind::Battery, "模擬電池溫度") {
                    action = Some(job);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (label, cmd, tip) in [
                ("模擬 AC 充電", "dumpsys battery set ac 1", "模擬直流充電"),
                ("模擬 USB 充電", "dumpsys battery set usb 1", "模擬 USB 充電"),
                ("模擬無線充電", "dumpsys battery set wireless 1", "模擬無線充電"),
                ("模擬非充電", "dumpsys battery set status 1", "模擬非充電"),
            ] {
                if ui.button(label).clicked() {
                    if let Some(job) = make_shell(adb_opt.clone(), serial_opt.clone(), cmd.to_string(), ActionKind::Battery, tip) {
                        action = Some(job);
                    }
                }
            }
        });
        if ui.button("重置電池狀態").clicked() {
            if let Some(job) = make_shell(adb_opt.clone(), serial_opt.clone(), "dumpsys battery reset".to_string(), ActionKind::Battery, "重置電池狀態") {
                confirm_req = Some(ConfirmRequest { message: "確定要重置電池狀態嗎？".to_string(), job });
            }
        }

        ui.add_space(10.0);
        ui.separator();
        ui.label(RichText::new("自動統計（CSV：時間,電量,溫度[,功率W]）").strong());
        let mut toggle_stats = false;
        ui.horizontal(|ui| {
            ui.label("間隔");
            egui::ComboBox::from_id_salt("battery_stats_interval")
                .selected_text(format!("{}s", self.battery_stats_interval_s))
                .width(70.0)
                .show_ui(ui, |ui| {
                    for sec in [1u32, 3, 5, 10, 30, 60] {
                        ui.selectable_value(&mut self.battery_stats_interval_s, sec, format!("{sec}s"));
                    }
                });
            ui.checkbox(&mut self.battery_stats_record_power, "記錄充電功率（需 com.jamcz.powerdumper）");
            let btn_text = if self.battery_stats_active { "停止" } else { "开始" };
            if ui.button(btn_text).clicked() {
                toggle_stats = true;
            }
            if self.battery_stats_loading {
                ui.spinner();
            }
        });
        if toggle_stats {
            if self.battery_stats_active {
                self.battery_stats_active = false;
                self.battery_stats_last_tick = None;
                self.set_status("電池統計已停止");
            } else if self.can_operate() {
                self.battery_stats_output.clear();
                self.battery_stats_active = true;
                self.battery_stats_next_secs = 0;
                self.battery_stats_last_tick = Some(Instant::now());
                self.battery_stats_loading = true;
                if let (Some(adb), Some(serial)) = (adb_opt.clone(), serial_opt.clone()) {
                    self.submit(Job::BatterySample {
                        adb,
                        serial,
                        record_power: self.battery_stats_record_power,
                    });
                }
            }
        }
        ui.add(
            egui::TextEdit::multiline(&mut self.battery_stats_output)
                .code_editor()
                .desired_rows(8)
                .desired_width(f32::INFINITY)
                .interactive(false),
        );

        if let Some(j) = action {
            self.submit(j);
        }
        if let Some(c) = confirm_req {
            self.confirm = Some(c);
        }
    }

    fn ui_scripts(&mut self, ui: &mut egui::Ui) {
        let serial_opt = self.selected_serial.clone();
        let adb_opt = self.adb_resolved.clone();
        let can = self.can_operate();
        let mut run_script = false;
        let mut quick_job: Option<Job> = None;

        ui.horizontal(|ui| {
            ui.heading("腳本與模擬");
            if self.script_busy {
                ui.spinner();
                ui.label("腳本執行中…");
            }
            if self.input_busy {
                ui.spinner();
                ui.label("輸入指令執行中…");
            }
        });
        if !can {
            ui.label("請先連接裝置，或到「設定」確認 adb 路徑有效。");
            return;
        }
        ui.add_space(4.0);
        ui.label(RichText::new("控機腳本（每行一條 adb shell 指令；# 開頭為註解，逐條執行）").strong());
        ui.add(
            egui::TextEdit::multiline(&mut self.script_text)
                .code_editor()
                .desired_rows(9)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            ui.label("指令間隔（毫秒）");
            ui.add(egui::DragValue::new(&mut self.script_delay_ms).speed(50).range(0..=5000));
            if ui.add_enabled(!self.script_busy, egui::Button::new("執行腳本")).clicked() {
                run_script = true;
            }
            if ui
                .add_enabled(!self.script_busy && !self.script_output.is_empty(), egui::Button::new("清空輸出"))
                .clicked()
            {
                self.script_output.clear();
            }
        });
        if run_script {
            if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                self.script_busy = true;
                let script = self.script_text.clone();
                let delay_ms = self.script_delay_ms as u64;
                self.submit(Job::Script {
                    adb,
                    serial: s,
                    script,
                    delay_ms,
                });
            }
        }
        ui.add_space(6.0);
        ui.label(RichText::new("輸出").strong());
        ui.add(
            egui::TextEdit::multiline(&mut self.script_output)
                .code_editor()
                .desired_rows(8)
                .desired_width(f32::INFINITY)
                .interactive(false),
        );

        ui.add_space(8.0);
        ui.separator();
        ui.label(RichText::new("按鍵模擬（input keyevent）").strong());
        ui.horizontal_wrapped(|ui| {
            let locked = self.input_busy;
            for (label, code) in [
                ("首頁", 3),
                ("返回", 4),
                ("最近任務", 187),
                ("電源", 26),
                ("音量 +", 24),
                ("音量 -", 25),
                ("靜音", 91),
                ("Enter", 66),
            ] {
                if ui.add_enabled(!locked, egui::Button::new(label)).clicked() {
                    if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                        quick_job = Some(Job::Shell {
                            adb,
                            serial: s,
                            cmd: format!("input keyevent {code}"),
                            kind: ActionKind::Other,
                            label: format!("按鍵 {label}"),
                        });
                    }
                }
            }
        });

        ui.add_space(8.0);
        ui.label(RichText::new("觸控模擬（input tap / swipe）").strong());
        ui.horizontal(|ui| {
            ui.label("X");
            ui.add(egui::DragValue::new(&mut self.tap_x).range(0..=4000));
            ui.label("Y");
            ui.add(egui::DragValue::new(&mut self.tap_y).range(0..=4000));
            if ui.add_enabled(!self.input_busy, egui::Button::new("點擊")).clicked() {
                if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                    quick_job = Some(Job::Shell {
                        adb,
                        serial: s,
                        cmd: format!("input tap {} {}", self.tap_x, self.tap_y),
                        kind: ActionKind::Other,
                        label: "觸控點擊".to_string(),
                    });
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("X1");
            ui.add(egui::DragValue::new(&mut self.swipe_x1).range(0..=4000));
            ui.label("Y1");
            ui.add(egui::DragValue::new(&mut self.swipe_y1).range(0..=4000));
            ui.label("X2");
            ui.add(egui::DragValue::new(&mut self.swipe_x2).range(0..=4000));
            ui.label("Y2");
            ui.add(egui::DragValue::new(&mut self.swipe_y2).range(0..=4000));
            ui.label("時間(ms)");
            ui.add(egui::DragValue::new(&mut self.swipe_ms).range(50..=3000));
            if ui.add_enabled(!self.input_busy, egui::Button::new("滑動")).clicked() {
                if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                    quick_job = Some(Job::Shell {
                        adb,
                        serial: s,
                        cmd: format!(
                            "input swipe {} {} {} {} {}",
                            self.swipe_x1, self.swipe_y1, self.swipe_x2, self.swipe_y2, self.swipe_ms
                        ),
                        kind: ActionKind::Other,
                        label: "觸控滑動".to_string(),
                    });
                }
            }
        });
        if let Some(job) = quick_job {
            self.submit(job);
        }
    }

    fn ui_screenshot(&mut self, ui: &mut egui::Ui) {
        let serial_opt = self.selected_serial.clone();
        let adb_opt = self.adb_resolved.clone();
        let can_capture = self.can_operate();
        let mut capture = false;
        ui.heading("截圖");
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("儲存路徑：");
            ui.add(egui::TextEdit::singleline(&mut self.screenshot_dest).desired_width(520.0));
            if ui.add_enabled(can_capture && !self.screenshot_loading, egui::Button::new("擷取螢幕")).clicked() {
                capture = true;
            }
            if self.screenshot_loading {
                ui.spinner();
            }
        });
        if capture {
            if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                self.screenshot_loading = true;
                let dest = self.screenshot_dest.trim().to_string();
                if dest.is_empty() {
                    self.screenshot_loading = false;
                    self.set_error("請填寫截圖儲存路徑");
                } else {
                    self.submit(Job::Screenshot { adb, serial: s, dest });
                }
            }
        }
        ui.add_space(8.0);
        if let Some(tex) = &self.screenshot_texture {
            let native = self.screenshot_dims.unwrap_or((tex.size()[0] as u32, tex.size()[1] as u32));
            let avail_w = (ui.available_width() - 16.0).max(160.0).min(720.0);
            let scale = (avail_w / native.0 as f32).min(1.0);
            let size = egui::vec2(native.0 as f32 * scale, native.1 as f32 * scale);
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                ui.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), size)));
            });
        } else if !can_capture {
            ui.label("請先連接裝置，或到「設定」確認 adb 路徑有效。");
        } else {
            ui.label("按「擷取螢幕」以 `adb exec-out screencap -p` 抓取畫面（PNG）。");
        }
    }

    fn ui_terminal(&mut self, ui: &mut egui::Ui) {
        let serial_opt = self.selected_serial.clone();
        let adb_opt = self.adb_resolved.clone();
        let can_run = self.can_operate();
        let mut run = false;
        ui.heading("ADB 終端");
        ui.label(RichText::new("可輸入完整 adb 命令（如 adb devices、adb -s <裝置> shell getprop）；未以 adb 開頭時自動以 adb shell 執行。").weak());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("adb 命令");
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.terminal_input)
                    .hint_text("adb devices 或 getprop ro.product.model")
                    .desired_width(620.0),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add_enabled(can_run && !self.terminal_busy, egui::Button::new("執行")).clicked() || enter {
                run = true;
            }
            if ui.button("清空").clicked() {
                self.terminal_output.clear();
            }
            if self.terminal_busy {
                ui.spinner();
            }
        });
        if run && can_run && !self.terminal_input.trim().is_empty() {
            if let (Some(adb), Some(s)) = (adb_opt, serial_opt) {
                if self.settings.clear_output {
                    self.terminal_output.clear();
                }
                let cmd = self.terminal_input.trim().to_string();
                self.terminal_busy = true;
                if cmd.eq_ignore_ascii_case("adb") || cmd.to_ascii_lowercase().starts_with("adb ") {
                    let parts = crate::adb::split_command_line(&cmd);
                    let args: Vec<String> = if parts.first().map(|p| p.eq_ignore_ascii_case("adb") || p.to_ascii_lowercase().ends_with("adb.exe")).unwrap_or(false) {
                        parts.into_iter().skip(1).collect()
                    } else { parts };
                    if args.is_empty() {
                        self.terminal_busy = false;
                        self.set_error("adb 後面的命令為空！");
                    } else {
                        self.submit(Job::AdbCommand { adb, args, label: cmd, serial: s });
                    }
                } else {
                    self.submit(Job::Shell {
                        adb,
                        serial: s,
                        label: cmd.clone(),
                        cmd,
                        kind: ActionKind::Terminal,
                    });
                }
            }
        }
        ui.add_space(6.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut self.terminal_output)
                    .code_editor()
                    .desired_rows(24)
                    .desired_width(f32::INFINITY)
                    .interactive(false),
            );
        });
    }

    fn ui_settings(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut detect = false;
        let mut save = false;
        let mut refresh = false;
        ui.heading("設定");
        ui.add_space(4.0);
        ui.label(RichText::new("ADB 執行檔").strong());
        ui.label(match &self.adb_resolved {
            Some(p) => format!("目前使用：{p}"),
            None => "目前找不到 adb.exe".to_string(),
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.adb_input)
                .hint_text("留空自動偵測；或填 adb.exe 完整路徑")
                .desired_width(620.0),
        );
        ui.horizontal(|ui| {
            if ui.button("自動偵測").clicked() {
                detect = true;
            }
            if ui.button("儲存並重新偵測").clicked() {
                save = true;
            }
            if ui.button("重新整理裝置").clicked() {
                refresh = true;
            }
        });
        if detect {
            self.adb_input.clear();
            let resolved = detect_adb("");
            self.adb_resolved = resolved.clone();
            self.devices.clear();
            self.selected_serial = None;
            self.reset_device_data();
            match &resolved {
                Some(p) => {
                    self.settings.adb_path.clear();
                    let _ = save_settings(&self.settings);
                    self.set_status(format!("偵測到 adb：{p}"));
                }
                None => self.set_error("找不到 adb.exe，請手動指定路徑"),
            }
            self.refresh_devices();
        }
        if save {
            let candidate = self.adb_input.trim().to_string();
            match resolve_adb_setting(&candidate) {
                Ok(path) => {
                    self.adb_resolved = Some(path);
                    self.settings.adb_path = candidate;
                    match save_settings(&self.settings) {
                        Ok(()) => self.set_status(format!("設定已儲存：{}", config_path().display())),
                        Err(e) => self.set_error(e),
                    }
                    self.devices.clear();
                    self.selected_serial = None;
                    self.reset_device_data();
                    self.refresh_devices();
                }
                Err(e) => {
                    // Validate BEFORE persisting. Keep a previously working adb;
                    // if there was none, make sure no stale device UI remains.
                    self.set_error(format!("{e}；設定未儲存"));
                    if self.adb_resolved.is_none() {
                        self.devices.clear();
                        self.selected_serial = None;
                        self.reset_device_data();
                        self.tracker.invalidate_all();
                    }
                }
            }
        }
        if refresh {
            self.refresh_devices();
        }

        ui.add_space(12.0);
        ui.separator();
        ui.label(RichText::new("外觀").strong());
        let mut dark = self.settings.dark_mode;
        if ui.checkbox(&mut dark, "深色模式").changed() {
            self.settings.dark_mode = dark;
            ctx.set_theme(if dark { egui::ThemePreference::Dark } else { egui::ThemePreference::Light });
            let _ = save_settings(&self.settings);
        }
        let mut allow_dg = self.settings.allow_downgrade;
        if ui.checkbox(&mut allow_dg, "允許降級安裝（adb install -r -d）").changed() {
            self.settings.allow_downgrade = allow_dg;
            let _ = save_settings(&self.settings);
        }
        let mut clear_in = self.settings.clear_input;
        if ui.checkbox(&mut clear_in, "ADB 終端執行後清空輸入").changed() {
            self.settings.clear_input = clear_in;
            let _ = save_settings(&self.settings);
        }
        let mut clear_out = self.settings.clear_output;
        if ui.checkbox(&mut clear_out, "ADB 終端執行前清空輸出").changed() {
            self.settings.clear_output = clear_out;
            let _ = save_settings(&self.settings);
        }
        ui.horizontal(|ui| {
            ui.label("預設啟動頁");
            let mut start = self.settings.start_page.min(TABS.len() - 1);
            let before = start;
            egui::ComboBox::from_id_salt("start_page")
                .selected_text(TABS[start].1)
                .width(140.0)
                .show_ui(ui, |ui| {
                    for (i, (_, label)) in TABS.iter().enumerate() {
                        ui.selectable_value(&mut start, i, *label);
                    }
                });
            if start != before {
                self.settings.start_page = start;
                let _ = save_settings(&self.settings);
            }
        });

        ui.add_space(12.0);
        ui.separator();
        ui.label(RichText::new("效能設計").strong());
        ui.label("• 直接啟動 adb.exe（不經過 cmd.exe），每條命令省下一個 process。");
        ui.label("• 所有 adb 呼叫都在背景 Tokio 執行緒非同步執行，UI 執行緒不會被阻塞。");
        ui.label("• 裝置資訊用 4 條並行 adb 命令一次取完，不再有重複的 GetDeviceData 執行緒。");
        ui.label("• 沒有常駐 CPU 頻率輪詢；CPU 頻率只在按「讀取 CPU 頻率」時讀取。");
        ui.label("• 每條 adb 命令都有逾時，逾時會中止子程序。");

        ui.add_space(12.0);
        ui.separator();
        ui.label(RichText::new("設定檔").weak());
        ui.monospace(config_path().display().to_string());
    }

    fn ui_about(&mut self, ui: &mut egui::Ui) {
        ui.heading("關於");
        ui.add_space(4.0);
        ui.label(RichText::new(format!("搞機工具箱 Rust 版 v{}", env!("CARGO_PKG_VERSION"))).size(16.0).strong());
        ui.label("以 Rust 重新實作的 Android ADB 桌面工具，原始 VB.NET WinForms 版本為 CzJam／Jamcz.com 的「搞机工具箱 v11.0.0」。");
        ui.label("本專案為獨立重寫，不包含原版的執行檔、資源或 adb 二進位檔；使用系統或設定指定的 adb.exe。");
        ui.add_space(8.0);
        ui.label("授權：MIT");
        ui.label("專案首頁：https://github.com/iskshadow195563/gaoji-toolkit-rs");
        ui.add_space(8.0);
        ui.separator();
        ui.label(RichText::new("功能").strong());
        ui.label("• 裝置資訊概覽與多裝置切換");
        ui.label("• CPU 各核心目前頻率（按需讀取）與可用頻率表（點擊核心）");
        ui.label("• 應用程式管理：搜尋、啟動、強制停止、啟用／停用、清除資料、卸載、提取 APK、安裝 APK");
        ui.label("• 顯示設定：解析度、密度、字體縮放、動畫縮放、螢幕逾時");
        ui.label("• 電池資訊與模擬設定（可還原）");
        ui.label("• 截圖（exec-out screencap -p）與預覽");
        ui.label("• ADB shell 終端");
        ui.label("• 控機腳本：多行 shell 指令依序執行、可設定間隔");
        ui.label("• 按鍵與觸控模擬：首頁／返回／電源／音量鍵、tap／swipe");
        ui.label("• 快速重啟：系統／Bootloader／Recovery／EDL／關機");
    }
}

fn auto_load_needed(loaded: bool, loading: bool, latch: &RetryLatch) -> bool {
    !loaded && !loading && latch.allows_auto()
}

fn selected_is_online(devices: &[Device], selected: Option<&str>) -> bool {
    selected
        .map(|s| devices.iter().any(|d| d.serial == s && d.is_online()))
        .unwrap_or(false)
}

fn valid_size(s: &str) -> bool {
    let Some((w, h)) = s.split_once('x').or_else(|| s.split_once('X')) else {
        return false;
    };
    w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok()
}

fn make_shell(adb: Option<String>, serial: Option<String>, cmd: String, kind: ActionKind, label: &str) -> Option<Job> {
    let (Some(adb), Some(serial)) = (adb, serial) else {
        return None;
    };
    Some(Job::Shell {
        adb,
        serial,
        cmd,
        kind,
        label: label.to_string(),
    })
}

impl eframe::App for GaojiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(resp) = self.ev_rx.try_recv() {
            self.handle_response(ctx, resp);
        }
        self.tick_battery_stats(ctx);
        self.maybe_load_tab();
        self.top_panel(ctx);
        self.nav_panel(ctx);
        self.central_panel(ctx);
        self.status_panel(ctx);
        self.confirm_dialog(ctx);
        if self.pending > 0 {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_latch_blocks_auto_until_manual_retry_or_reenter() {
        let mut latch = RetryLatch::default();
        assert!(auto_load_needed(false, false, &latch));
        assert!(!auto_load_needed(false, true, &latch), "loading must prevent a duplicate request");
        latch.on_failure();
        assert!(!latch.allows_auto(), "auto tab load must stay latched after a failure");
        assert!(!auto_load_needed(false, false, &latch));
        latch.on_manual_retry();
        assert!(auto_load_needed(false, false, &latch));
        latch.on_failure();
        latch.on_enter_tab();
        assert!(auto_load_needed(false, false, &latch));
        latch.on_failure();
        latch.on_success();
        assert!(auto_load_needed(false, false, &latch));
        assert!(!auto_load_needed(true, false, &latch), "already loaded data must not auto-refetch");
    }

    #[test]
    fn icon_hide_selection_roundtrips_blacklist_tokens() {
        let sel = IconHideSelection::from_blacklist("rotate,ime,clock,wifi,battery,cast");
        assert!(sel.clock && sel.wifi && sel.battery && sel.cast);
        assert!(!sel.nfc && !sel.bluetooth);
        let out = sel.to_blacklist();
        assert!(out.contains("rotate"), "{out}");
        assert!(out.contains("clock"), "{out}");
        assert!(out.contains("cast"), "{out}");
        assert!(!out.contains("nfc"), "{out}");
    }

    #[test]
    fn offline_or_unauthorized_selection_is_not_operable() {
        let devices = crate::model::parse_devices(
            "List of devices attached\r\nONLINE1\tdevice\r\nOFFLINE1\toffline\r\nUNAUTH1\tunauthorized\r\n",
        );
        assert!(selected_is_online(&devices, Some("ONLINE1")));
        assert!(!selected_is_online(&devices, Some("OFFLINE1")));
        assert!(!selected_is_online(&devices, Some("UNAUTH1")));
        assert!(!selected_is_online(&devices, Some("MISSING")));
        assert!(!selected_is_online(&devices, None));
    }
}
