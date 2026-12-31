use crate::adb::{detect_adb, resolve_adb_setting, PackageFilter};
use crate::file_dialog::{self, FileFilter};
use crate::jobs::{
    job_topic, run_request, ActionKind, Event, Job, Request, RequestTracker, Response,
    UninstallKind,
};
use crate::model::{timeout_label, trim_output_tail, Device, DeviceOverview, DisplayState, SystemUiState};
use crate::original_ops::{self, GOOGLE_PACKAGES};
use crate::script_gen::{
    self, delay_fragment, input_text_fragment, key_fragment, loop_fragment, pointer_location_command,
    replace_char_range, software_fragment, swipe_fragment, system_fragment, touch_fragment, KeySim,
    SoftwareAction, SystemAction, TouchMode,
};
use eframe::egui::{self, Color32, RichText};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

const TABS: [(Tab, &str); 10] = [
    (Tab::Overview, "設備概覽"),
    (Tab::Apps, "應用管理"),
    (Tab::Display, "顯示與系統"),
    (Tab::SystemUi, "系統介面"),
    (Tab::Battery, "電池"),
    (Tab::NoLevel, "無級調節"),
    (Tab::Scripts, "控机脚本"),
    (Tab::Terminal, "ADB 終端"),
    (Tab::Settings, "設定"),
    (Tab::About, "關於"),
];

const START_TABS: [(&str, Tab); 8] = [
    ("主页", Tab::Overview),
    ("软件管理", Tab::Apps),
    ("显示设置", Tab::Display),
    ("系统界面", Tab::SystemUi),
    ("电池管理", Tab::Battery),
    ("无级调节", Tab::NoLevel),
    ("控机脚本", Tab::Scripts),
    ("ADB终端", Tab::Terminal),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Overview,
    Apps,
    Display,
    SystemUi,
    Battery,
    NoLevel,
    Scripts,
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
    ass_help: bool,
    auto_fill: bool,
    push_path: String,
    push_to_pc: bool,
    push_to_pc_delete: bool,
    start_tab: String,
    theme_num: u8,
    show_android10: bool,
    mi_safe_debug: bool,
    show_always_free_diag: bool,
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
            ass_help: false,
            auto_fill: true,
            push_path: "/sdcard/".to_string(),
            push_to_pc: false,
            push_to_pc_delete: false,
            start_tab: String::new(),
            theme_num: 3,
            show_android10: true,
            mi_safe_debug: false,
            show_always_free_diag: true,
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

#[derive(Clone)]
struct BatchDialog {
    title: String,
    message: String,
    log_path: Option<String>,
}

#[derive(Clone)]
struct SystemUninstallFlow {
    pkg: String,
    stage: u8,
}

#[derive(Clone)]
struct AppMetadataUi {
    label: String,
    icon: Option<egui::TextureHandle>,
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
    density_unit_dp: bool,
    font_input: f32,
    win_anim_input: f32,
    trans_anim_input: f32,
    animator_anim_input: f32,
    timeout_input_ms: Option<u32>,
    nolevel_font: u32,
    nolevel_window: u32,
    nolevel_transition: u32,
    nolevel_animator: u32,
    nolevel_lock_secs: String,
    package_busy: bool,
    input_busy: bool,
    packages: Vec<String>,
    package_filter: PackageFilter,
    package_search: String,
    packages_loading: bool,
    packages_loaded: bool,
    selected_pkg: Option<String>,
    app_metadata: HashMap<String, AppMetadataUi>,
    app_metadata_loading: Option<String>,
    apk_dest_dir: String,
    screenshots_dir: PathBuf,
    metadata_cache_dir: PathBuf,
    log_dir: PathBuf,
    google_checks: [bool; 18],
    foreground_pkg: String,
    foreground_activity: String,
    foreground_loading: bool,
    foreground_next: Option<Instant>,
    wireless_busy: bool,
    theme_cycle_pos: u8,
    android10_checked: bool,
    mi_notice_checked: bool,
    diag_started: Instant,
    free_notice_checked: bool,
    show_free_notice: bool,
    batch_dialog: Option<BatchDialog>,
    system_uninstall: Option<SystemUninstallFlow>,
    show_screenshot_window: bool,
    battery_level_input: u32,
    battery_temp_input: f32,
    battery_stats_active: bool,
    battery_stats_loading: bool,
    battery_stats_interval_s: u32,
    battery_stats_next_secs: u64,
    battery_stats_last_tick: Option<Instant>,
    battery_stats_record_power: bool,
    battery_power_enabling: bool,
    battery_stats_output: String,
    script_dir: PathBuf,
    script_files: Vec<String>,
    script_selected: Option<String>,
    script_text: String,
    script_editor_selection: (usize, usize),
    script_focus_pending: bool,
    script_auto_delay: bool,
    script_new_name: String,
    script_new_author: String,
    script_new_time: String,
    show_new_script: bool,
    show_key_sim: bool,
    show_run_ctl: bool,
    show_soft_sim: bool,
    show_sys_ctl: bool,
    show_touch_sim: bool,
    show_ass_help: bool,
    run_ctl_delay: String,
    run_ctl_var: String,
    run_ctl_count: String,
    soft_action: usize,
    soft_pkg: String,
    sys_text: String,
    touch_mode: usize,
    touch_x: String,
    touch_y: String,
    touch_ms: String,
    touch_x1: String,
    touch_y1: String,
    touch_x2: String,
    touch_y2: String,
    touch_swipe_ms: String,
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

fn apply_app_theme(ctx: &egui::Context, dark_mode: bool, theme_num: u8) {
    ctx.set_theme(if dark_mode {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
    let palette = original_ops::theme_palette(theme_num);
    let primary = Color32::from_rgb(
        palette.primary[0],
        palette.primary[1],
        palette.primary[2],
    );
    let accent = Color32::from_rgb(
        palette.accent[0],
        palette.accent[1],
        palette.accent[2],
    );
    let mut visuals = if dark_mode {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.selection.bg_fill = primary;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, accent);
    visuals.hyperlink_color = accent;
    visuals.widgets.active.bg_fill = primary;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, accent);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.5_f32, accent);
    ctx.set_visuals(visuals);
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
        let initial_tab = if !settings.start_tab.is_empty() {
            START_TABS
                .iter()
                .find(|(key, _)| *key == settings.start_tab)
                .map(|(_, tab)| *tab)
        } else {
            TABS.get(settings.start_page).map(|(tab, _)| *tab)
        }
        .unwrap_or(Tab::Overview);
        apply_app_theme(&cc.egui_ctx, settings.dark_mode, settings.theme_num);
        let (job_tx, ev_rx) = spawn_worker(&cc.egui_ctx);
        let adb_input = settings.adb_path.clone();
        let adb_resolved = resolve_adb_setting(&adb_input).ok();
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let screenshot_dest = exe_dir.join("screenshots").join("screenshot.png").display().to_string();
        let apk_dest_dir = exe_dir.join("ApkExt").display().to_string();
        let log_dir = exe_dir.join("Log");
        let script_dir = script_gen::default_script_dir();
        let mut startup_script_error = script_gen::ensure_script_dir(&script_dir).err();
        let script_files = match script_gen::list_scripts(&script_dir) {
            Ok(files) => files,
            Err(e) => {
                if startup_script_error.is_none() {
                    startup_script_error = Some(e);
                }
                Vec::new()
            }
        };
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
            density_unit_dp: false,
            font_input: 1.0,
            win_anim_input: 1.0,
            trans_anim_input: 1.0,
            animator_anim_input: 1.0,
            timeout_input_ms: None,
            nolevel_font: 75,
            nolevel_window: 100,
            nolevel_transition: 100,
            nolevel_animator: 75,
            nolevel_lock_secs: String::new(),
            package_busy: false,
            input_busy: false,
            packages: Vec::new(),
            package_filter: PackageFilter::All,
            package_search: String::new(),
            packages_loading: false,
            packages_loaded: false,
            selected_pkg: None,
            app_metadata: HashMap::new(),
            app_metadata_loading: None,
            apk_dest_dir,
            screenshots_dir: exe_dir.join("Screenshots"),
            metadata_cache_dir: exe_dir.join("Cache"),
            log_dir,
            google_checks: [false; 18],
            foreground_pkg: "获取中...".to_string(),
            foreground_activity: "获取中...".to_string(),
            foreground_loading: false,
            foreground_next: None,
            wireless_busy: false,
            theme_cycle_pos: 0,
            android10_checked: false,
            mi_notice_checked: false,
            diag_started: Instant::now(),
            free_notice_checked: false,
            show_free_notice: false,
            batch_dialog: None,
            system_uninstall: None,
            show_screenshot_window: false,
            battery_level_input: 80,
            battery_temp_input: 30.0,
            battery_stats_active: false,
            battery_stats_loading: false,
            battery_stats_interval_s: 3,
            battery_stats_next_secs: 0,
            battery_stats_last_tick: None,
            battery_stats_record_power: false,
            battery_power_enabling: false,
            battery_stats_output: String::new(),
            script_dir,
            script_files,
            script_selected: None,
            script_text: "未选择脚本".to_string(),
            script_editor_selection: (0, 0),
            script_focus_pending: false,
            script_auto_delay: false,
            script_new_name: String::new(),
            script_new_author: String::new(),
            script_new_time: String::new(),
            show_new_script: false,
            show_key_sim: false,
            show_run_ctl: false,
            show_soft_sim: false,
            show_sys_ctl: false,
            show_touch_sim: false,
            show_ass_help: false,
            run_ctl_delay: String::new(),
            run_ctl_var: "n".to_string(),
            run_ctl_count: String::new(),
            soft_action: 0,
            soft_pkg: String::new(),
            sys_text: String::new(),
            touch_mode: 0,
            touch_x: String::new(),
            touch_y: String::new(),
            touch_ms: String::new(),
            touch_x1: String::new(),
            touch_y1: String::new(),
            touch_x2: String::new(),
            touch_y2: String::new(),
            touch_swipe_ms: String::new(),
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
        } else if let Some(e) = startup_script_error {
            app.set_error(e);
        }
        app.refresh_devices();
        if app.tab == Tab::Scripts {
            app.enter_scripts_tab(&cc.egui_ctx);
        }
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
            | Job::Install { .. }
            | Job::InstallBatch { .. }
            | Job::PushBatch { .. }
            | Job::GoogleBatch { .. }
            | Job::PackageInfo { .. }
            | Job::UninstallLockQuery { .. }
            | Job::UninstallLockSet { .. }
            | Job::UninstallProbe { .. }
            | Job::SmartUninstall { .. } => (true, false),
            Job::Shell { kind: ActionKind::Other, .. }
            | Job::PhoneScreenshot { .. } => (false, true),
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
        self.app_metadata.clear();
        self.app_metadata_loading = None;
        self.screenshot_texture = None;
        self.screenshot_dims = None;
        self.screenshot_loading = false;
        self.battery_stats_active = false;
        self.battery_stats_loading = false;
        self.battery_power_enabling = false;
        self.battery_stats_last_tick = None;
        self.battery_stats_output.clear();
        self.package_busy = false;
        self.input_busy = false;
        self.terminal_busy = false;
        self.terminal_output.clear();
        self.foreground_pkg = "获取中...".to_string();
        self.foreground_activity = "获取中...".to_string();
        self.foreground_loading = false;
        self.foreground_next = None;
        self.wireless_busy = false;
        self.android10_checked = false;
        self.mi_notice_checked = false;
        self.confirm = None;
        self.batch_dialog = None;
        self.system_uninstall = None;
        self.show_screenshot_window = false;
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

    fn tick_foreground(&mut self, ctx: &egui::Context) {
        if self.tab != Tab::Apps || !self.can_operate() {
            if self.tab != Tab::Apps {
                self.foreground_next = None;
            }
            return;
        }
        let now = Instant::now();
        if self.foreground_next.is_none() {
            self.foreground_next = Some(now);
        }
        let due = self
            .foreground_next
            .map(|t| now >= t)
            .unwrap_or(false);
        if due && !self.foreground_loading {
            self.foreground_next = Some(now + Duration::from_secs(1));
            if let (Some(adb), Some(serial)) =
                (self.adb_resolved.clone(), self.selected_serial.clone())
            {
                self.foreground_loading = true;
                self.submit(Job::Foreground { adb, serial });
            }
        }
        if let Some(next) = self.foreground_next {
            let wait = next
                .saturating_duration_since(Instant::now())
                .max(Duration::from_millis(50));
            ctx.request_repaint_after(wait);
        }
    }

    fn maybe_show_android10_notice(&mut self) {
        if self.tab != Tab::SystemUi || self.android10_checked {
            return;
        }
        let Some(overview) = self.overview.as_ref() else {
            return;
        };
        let Ok(sdk) = overview.sdk.trim().parse::<u32>() else {
            return;
        };
        self.android10_checked = true;
        if sdk > 28 && self.settings.show_android10 {
            self.batch_dialog = Some(BatchDialog {
                title: "警告".to_string(),
                message: "检测到你的系统大于Android 10，部分功能可能不受支持，无需反馈！"
                    .to_string(),
                log_path: None,
            });
            self.settings.show_android10 = false;
            let _ = save_settings(&self.settings);
        }
    }

    fn maybe_show_mi_notice(&mut self) {
        if self.mi_notice_checked {
            return;
        }
        let Some(overview) = self.overview.as_ref() else {
            return;
        };
        self.mi_notice_checked = true;
        if original_ops::is_xiaomi_brand(&overview.brand) && !self.settings.mi_safe_debug {
            self.batch_dialog = Some(BatchDialog {
                title: "小米手机注意事项".to_string(),
                message: "MIUI或HyperOS系统还需打开USB调试（安全设置），USB安装，才可使用本工具全部功能！"
                    .to_string(),
                log_path: None,
            });
        }
        // The original marks this flag after the first device-data read even
        // for non-Xiaomi devices.
        self.settings.mi_safe_debug = true;
        let _ = save_settings(&self.settings);
    }

    fn tick_free_notice(&mut self, ctx: &egui::Context) {
        if self.free_notice_checked {
            return;
        }
        let elapsed = self.diag_started.elapsed();
        if elapsed >= Duration::from_secs(10) {
            self.free_notice_checked = true;
            if self.settings.show_always_free_diag {
                self.show_free_notice = true;
            }
        } else {
            let remaining = Duration::from_secs(10)
                .saturating_sub(elapsed)
                .min(Duration::from_secs(1));
            ctx.request_repaint_after(remaining.max(Duration::from_millis(50)));
        }
    }

    fn free_notice_window(&mut self, ctx: &egui::Context) {
        if !self.show_free_notice {
            return;
        }
        let mut open = true;
        let mut accepted = false;
        egui::Window::new("本工具永久免费，谨防倒卖！")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.label("点击【我了解这是免费软件】查看官网与作者主页，且下次不再提示");
                ui.add_space(10.0);
                if ui.button("我了解这是免费软件").clicked() {
                    accepted = true;
                }
            });
        if accepted {
            let _ = script_gen::open_url("https://www.jamcz.com");
            let _ = script_gen::open_url("https://space.bilibili.com/251013709");
            self.settings.show_always_free_diag = false;
            let _ = save_settings(&self.settings);
            self.show_free_notice = false;
        } else if !open {
            self.show_free_notice = false;
        }
    }

    fn maybe_load_tab(&mut self) {
        if !self.can_operate() {
            return;
        }
        match self.tab {
            Tab::Display | Tab::NoLevel => {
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
                            self.nolevel_font = (state.font_scale / 0.04).round().clamp(0.0, 100.0) as u32;
                            self.nolevel_window = (state.window_scale / 0.04).round().clamp(0.0, 100.0) as u32;
                            self.nolevel_transition = (state.transition_scale / 0.04).round().clamp(0.0, 100.0) as u32;
                            self.nolevel_animator = (state.animator_scale / 0.04).round().clamp(0.0, 100.0) as u32;
                            self.nolevel_lock_secs = state
                                .screen_timeout_ms
                                .map(original_ops::format_timeout_seconds)
                                .unwrap_or_default();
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
                            if let Some((op, pkg)) = original_ops::history_op_for_label(&label) {
                                let ts = crate::local_time::history_timestamp();
                                if let Err(e) =
                                    original_ops::append_history(&self.log_dir, &ts, op, &pkg)
                                {
                                    self.set_error(e);
                                }
                            }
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
                            if label == "去除 WiFi 的 x 或 ！" {
                                self.batch_dialog = Some(BatchDialog {
                                    title: "操作完成！".to_string(),
                                    message: "可在WiFi连接时手动开关飞行模式查看是否生效"
                                        .to_string(),
                                    log_path: None,
                                });
                            }
                            self.load_sysui();
                        }
                        ActionKind::NoLevel => {
                            self.set_status(label);
                            self.load_display();
                            self.load_overview();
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
            Event::InstallBatch { serial, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.package_busy = false;
                match result {
                    Ok(summary) => {
                        let failed = summary.total.saturating_sub(summary.success);
                        self.batch_dialog = Some(BatchDialog {
                            title: format!("本次安装 {} 个软件", summary.total),
                            message: format!(
                                "成功 {} 个，失败 {} 个",
                                summary.success, failed
                            ),
                            log_path: if failed > 0 {
                                Some(self.log_file_path())
                            } else {
                                None
                            },
                        });
                        self.set_status(format!(
                            "安装完成：成功 {} / {}",
                            summary.success, summary.total
                        ));
                        self.load_packages();
                        self.load_overview();
                    }
                    Err(e) => self.set_error(format!("安装失败：{e}")),
                }
            }
            Event::PushBatch { serial, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.package_busy = false;
                match result {
                    Ok(summary) => {
                        let failed = summary.total.saturating_sub(summary.success);
                        self.batch_dialog = Some(BatchDialog {
                            title: format!("本次发送 {} 个文件", summary.total),
                            message: format!(
                                "成功 {} 个，失败 {} 个",
                                summary.success, failed
                            ),
                            log_path: if failed > 0 {
                                Some(self.log_file_path())
                            } else {
                                None
                            },
                        });
                        self.set_status(format!(
                            "发送完成：成功 {} / {}",
                            summary.success, summary.total
                        ));
                    }
                    Err(e) => self.set_error(format!("发送失败：{e}")),
                }
            }
            Event::GoogleBatch {
                serial,
                enable,
                result,
            } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.package_busy = false;
                match result {
                    Ok(_) => {
                        self.set_status(if enable {
                            "已启用所选项"
                        } else {
                            "已禁用所选项"
                        });
                        self.load_packages();
                    }
                    Err(e) => self.set_error(format!("Google 套件操作失败：{e}")),
                }
            }
            Event::Foreground { serial, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.foreground_loading = false;
                match result {
                    Ok((pkg, activity)) => {
                        if pkg != "获取中..." {
                            self.foreground_pkg = pkg.clone();
                            self.foreground_activity = activity;
                            if self.settings.auto_fill && !pkg.is_empty() {
                                self.selected_pkg = Some(pkg);
                            }
                        } else {
                            self.foreground_pkg = pkg;
                            self.foreground_activity = activity;
                        }
                    }
                    Err(_) => {
                        self.foreground_pkg = "获取中...".to_string();
                        self.foreground_activity = "获取中...".to_string();
                    }
                }
                if self.tab == Tab::Apps {
                    self.foreground_next = Some(Instant::now() + Duration::from_secs(1));
                }
            }
            Event::PowerdumperEnable { serial, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    self.battery_power_enabling = false;
                    return;
                }
                self.battery_power_enabling = false;
                match result {
                    Ok(()) => {
                        self.battery_stats_record_power = true;
                        self.set_status("已启动《功率计》App，可锁屏后自动读取功率");
                    }
                    Err(e) if e == "APP_MISSING" => {
                        self.battery_stats_record_power = false;
                        self.batch_dialog = Some(BatchDialog {
                            title: "App未安装".to_string(),
                            message: "请先安装《功率计》App".to_string(),
                            log_path: None,
                        });
                    }
                    Err(e) => {
                        self.battery_stats_record_power = false;
                        self.set_error(format!("启动《功率计》App失败：{e}"));
                    }
                }
            }
            Event::AppMetadata {
                serial,
                pkg,
                result,
            } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    if self.app_metadata_loading.as_deref() == Some(pkg.as_str()) {
                        self.app_metadata_loading = None;
                    }
                    return;
                }
                if self.app_metadata_loading.as_deref() == Some(pkg.as_str()) {
                    self.app_metadata_loading = None;
                }
                match result {
                    Ok(meta) => {
                        let icon = meta.icon_png.and_then(|bytes| {
                            let img = image::load_from_memory(&bytes).ok()?;
                            let rgba = img.to_rgba8();
                            let (w, h) = rgba.dimensions();
                            let color = egui::ColorImage::from_rgba_unmultiplied(
                                [w as usize, h as usize],
                                rgba.as_raw(),
                            );
                            Some(ctx.load_texture(
                                format!("app-icon-{pkg}"),
                                color,
                                egui::TextureOptions::LINEAR,
                            ))
                        });
                        self.app_metadata.insert(
                            pkg,
                            AppMetadataUi {
                                label: meta.label,
                                icon,
                            },
                        );
                    }
                    Err(_) => {
                        // Cache the fallback so a broken APK does not retrigger
                        // a pull on every frame.
                        self.app_metadata.insert(
                            pkg.clone(),
                            AppMetadataUi {
                                label: pkg,
                                icon: None,
                            },
                        );
                    }
                }
            }
            Event::Wireless {
                serial,
                connect: _,
                result,
            } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    self.wireless_busy = false;
                    return;
                }
                self.wireless_busy = false;
                match result {
                    Ok(msg) => {
                        self.set_status(msg);
                        self.refresh_devices();
                    }
                    Err(e) => self.set_error(format!("网络调试失败：{e}")),
                }
            }
            Event::PackageInfo {
                serial,
                pkg,
                result,
            } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.package_busy = false;
                match result {
                    Ok(info) => {
                        self.batch_dialog = Some(BatchDialog {
                            title: "软件信息".to_string(),
                            message: info,
                            log_path: None,
                        });
                        self.set_status(format!("已讀取 {pkg} 資訊"));
                    }
                    Err(e) => self.set_error(format!("获取 {pkg} 信息失败：{e}")),
                }
            }
            Event::UninstallLockQuery {
                serial,
                pkg,
                result,
            } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.package_busy = false;
                match result {
                    Ok(info) => {
                        let message = if info.locked {
                            format!("{pkg} 已被禁止卸载，是否允许？")
                        } else {
                            format!("{pkg} 当前可卸载，是否禁止卸载？")
                        };
                        if let (Some(adb), Some(serial)) =
                            (self.adb_resolved.clone(), self.selected_serial.clone())
                        {
                            self.confirm = Some(ConfirmRequest {
                                message: format!("状态 / {message}"),
                                job: Job::UninstallLockSet {
                                    adb,
                                    serial,
                                    pkg,
                                    num: info.num,
                                    allow: info.locked,
                                },
                            });
                        }
                    }
                    Err(e) => self.set_error(format!("卸载锁设置失败：{e}")),
                }
            }
            Event::UninstallLockSet { serial, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.package_busy = false;
                match result {
                    Ok(msg) => self.set_status(msg),
                    Err(e) => self.set_error(format!("卸载锁设置失败：{e}")),
                }
            }
            Event::UninstallProbe {
                serial,
                pkg,
                result,
            } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.package_busy = false;
                match result {
                    Ok(UninstallKind::ThirdParty) => {
                        if let (Some(adb), Some(serial)) =
                            (self.adb_resolved.clone(), self.selected_serial.clone())
                        {
                            self.confirm = Some(ConfirmRequest {
                                message: format!("卸载 {pkg} ?"),
                                job: Job::SmartUninstall {
                                    adb,
                                    serial,
                                    pkg,
                                    kind: UninstallKind::ThirdParty,
                                },
                            });
                        }
                    }
                    Ok(UninstallKind::System) => {
                        self.system_uninstall = Some(SystemUninstallFlow {
                            pkg,
                            stage: 0,
                        });
                    }
                    Ok(UninstallKind::Missing) => {
                        self.set_error(format!("{pkg} 不存在！"));
                    }
                    Err(e) => self.set_error(format!("卸载检测失败：{e}")),
                }
            }
            Event::SmartUninstall {
                serial,
                pkg,
                kind,
                result,
            } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.package_busy = false;
                match result {
                    Ok(msg) => {
                        self.set_status(msg);
                        let op = match kind {
                            UninstallKind::System => Some("卸载(系统软件)"),
                            UninstallKind::ThirdParty => Some("卸载      "),
                            UninstallKind::Missing => None,
                        };
                        if let Some(op) = op {
                            let ts = crate::local_time::history_timestamp();
                            let _ = original_ops::append_history(
                                &self.log_dir,
                                &ts,
                                op,
                                &pkg,
                            );
                        }
                        self.load_packages();
                        self.load_overview();
                    }
                    Err(e) => self.set_error(format!("卸载 {pkg} 失败：{e}")),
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
            Event::PhoneScreenshot { serial, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                self.input_busy = false;
                match result {
                    Ok(msg) => self.set_status(msg),
                    Err(e) => self.set_error(format!("手机截屏失败：{e}")),
                }
            }
            Event::Script { serial, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
                match result {
                    Ok(_log) => {
                        self.set_status("腳本執行完成");
                    }
                    Err(log_or_err) => {
                        self.set_error(format!("腳本執行失敗：{log_or_err}"));
                    }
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
                Tab::Display | Tab::NoLevel => self.display_retry.on_enter_tab(),
                Tab::SystemUi => self.sysui_retry.on_enter_tab(),
                Tab::Apps => {
                    self.packages_retry.on_enter_tab();
                    self.foreground_next = Some(Instant::now());
                    self.foreground_loading = false;
                }
                Tab::Battery => self.overview_retry.on_enter_tab(),
                Tab::Scripts => self.enter_scripts_tab(ctx),
                _ => {}
            }
            if new_tab != Tab::Apps {
                self.foreground_next = None;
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
            Tab::NoLevel => self.ui_nolevel(ui),
            Tab::Scripts => self.ui_scripts(ui),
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
        let mut wireless_action: Option<bool> = None;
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
                    kv(ui, "ODM 代號", if ov.odm.is_empty() { "N/A" } else { &ov.odm });
                    kv(ui, "Android", &format!("{}（API {}）", ov.android, ov.sdk));
                    kv(ui, "CPU ABI", if ov.abi.is_empty() { "未知" } else { &ov.abi });
                    kv(ui, "SoC／平台", if ov.soc.is_empty() { "未知" } else { &ov.soc });
                    kv(ui, "主板 ID", if ov.board_id.is_empty() { "N/A" } else { &ov.board_id });
                    kv(ui, "內核版本", if ov.kernel.is_empty() { "N/A" } else { &ov.kernel });
                    kv(ui, "閃存類型", if ov.flash_type.is_empty() { "N/A" } else { &ov.flash_type });
                    let uptime = ov
                        .uptime_secs
                        .map(crate::model::format_uptime)
                        .unwrap_or_else(|| "N/A".to_string());
                    kv(ui, "已開機", &uptime);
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
            let cpu_rgb = original_ops::theme_palette(self.settings.theme_num).cpu_text;
            let cpu_color = Color32::from_rgb(cpu_rgb[0], cpu_rgb[1], cpu_rgb[2]);
            ui.horizontal_wrapped(|ui| {
                for (i, f) in freqs.iter().enumerate() {
                    if ui
                        .add(egui::Button::new(
                            RichText::new(format!("CPU{i}: {f} MHz")).color(cpu_color),
                        ))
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
            if ui.add_enabled(can, egui::Button::new("重啟到 Fastbootd")).clicked() {
                self.ask_reboot("確定要進入 Fastbootd 模式嗎？此功能僅對動態分區機型生效。", "fastboot");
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
            let wireless = self
                .selected_serial
                .as_deref()
                .map(|s| s.contains(':') || s.contains("tcp"))
                .unwrap_or(false);
            let label = if wireless { "断开" } else { "网络调试" };
            if ui
                .add_enabled(can && !self.wireless_busy, egui::Button::new(label))
                .clicked()
            {
                wireless_action = Some(!wireless);
            }
        });
        if let Some(connect) = wireless_action {
            if let (Some(adb), Some(serial)) =
                (self.adb_resolved.clone(), self.selected_serial.clone())
            {
                self.wireless_busy = true;
                self.submit(Job::Wireless {
                    adb,
                    serial,
                    connect,
                });
            }
        }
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
        egui::ScrollArea::vertical()
            .id_salt("apps_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.ui_apps_inner(ui);
            });
    }

    fn ui_apps_inner(&mut self, ui: &mut egui::Ui) {
        let serial_opt = self.selected_serial.clone();
        let adb_opt = self.adb_resolved.clone();
        let mut reload = false;
        let mut action: Option<Job> = None;
        let mut confirm_req: Option<ConfirmRequest> = None;
        let mut install_clicked = false;
        let mut push_clicked = false;
        let mut google_enable = false;
        let mut google_disable = false;

        ui.heading("應用管理");
        if !self.can_operate() || serial_opt.is_none() || adb_opt.is_none() {
            ui.label("請先連接在線裝置，或到「設定」確認 adb 路徑有效。");
            return;
        }
        let locked = self.package_busy
            || self.packages_loading
            || self.confirm.is_some()
            || self.batch_dialog.is_some();
        let mut history_clicked = false;
        ui.horizontal(|ui| {
            let mut auto_fill = self.settings.auto_fill;
            if ui.checkbox(&mut auto_fill, "自动填充").changed() {
                self.settings.auto_fill = auto_fill;
                let _ = save_settings(&self.settings);
                if auto_fill {
                    if self.foreground_pkg != "获取中..." {
                        self.selected_pkg = Some(self.foreground_pkg.clone());
                    }
                } else {
                    self.selected_pkg = None;
                }
            }
            ui.label(format!("前台包名：{}", self.foreground_pkg));
            ui.label(format!("Activity：{}", self.foreground_activity));
            if self.foreground_loading {
                ui.spinner();
            }
            if ui.button("操作记录").clicked() {
                history_clicked = true;
            }
        });
        if history_clicked {
            let history = self.log_dir.join("history.txt");
            if history.exists() {
                let _ = script_gen::open_url(&history.display().to_string());
            } else {
                self.set_status("没有任何操作记录！");
            }
        }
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
        let mut metadata_request: Option<Job> = None;
        if let Some(pkg) = &chosen {
            if !self.app_metadata.contains_key(pkg)
                && self.app_metadata_loading.as_deref() != Some(pkg.as_str())
            {
                if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                    self.app_metadata_loading = Some(pkg.clone());
                    metadata_request = Some(Job::AppMetadata {
                        adb,
                        serial: s,
                        pkg: pkg.clone(),
                        cache_dir: self.metadata_cache_dir.display().to_string(),
                    });
                }
            }
        }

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
                                let display = self
                                    .app_metadata
                                    .get(p)
                                    .filter(|meta| meta.label != *p)
                                    .map(|meta| format!("{}  ·  {}", meta.label, p))
                                    .unwrap_or_else(|| p.clone());
                                if ui.selectable_label(chosen.as_deref() == Some(p.as_str()), &display).clicked() {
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
                    let metadata = self.app_metadata.get(pkg).cloned();
                    if let Some(meta) = metadata {
                        ui.horizontal(|ui| {
                            if let Some(icon) = &meta.icon {
                                ui.add(egui::Image::new(egui::load::SizedTexture::new(
                                    icon.id(),
                                    egui::vec2(44.0, 44.0),
                                )));
                            }
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&meta.label).size(16.0).strong());
                                if meta.label != *pkg {
                                    ui.label(RichText::new(pkg).weak());
                                }
                            });
                        });
                    } else {
                        ui.label(RichText::new(pkg).size(16.0).strong());
                        if self.app_metadata_loading.as_deref() == Some(pkg.as_str()) {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new("正在讀取應用名稱與圖示…").weak());
                            });
                        }
                    }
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
                                    cmd: format!("pm disable-user {pkg}"),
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
                        if ui.add_enabled(!locked, egui::Button::new("卸载")).clicked() {
                            if let (Some(adb), Some(s)) =
                                (adb_opt.clone(), serial_opt.clone())
                            {
                                action = Some(Job::UninstallProbe {
                                    adb,
                                    serial: s,
                                    pkg: pkg.clone(),
                                });
                            }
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
                        if ui
                            .add_enabled(!locked, egui::Button::new("保留数据卸载"))
                            .clicked()
                        {
                            confirm_req = Some(ConfirmRequest {
                                message: format!("保留数据卸载 {pkg} ?"),
                                job: Job::Shell {
                                    adb: adb.clone(),
                                    serial: s.clone(),
                                    cmd: format!("pm uninstall -k {pkg}"),
                                    kind: ActionKind::Package,
                                    label: format!("保留資料卸載 {pkg}"),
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
                        if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                            if ui
                                .add_enabled(!locked, egui::Button::new("软件信息"))
                                .clicked()
                            {
                                action = Some(Job::PackageInfo {
                                    adb: adb.clone(),
                                    serial: s.clone(),
                                    pkg: pkg.clone(),
                                });
                            }
                            if ui
                                .add_enabled(!locked, egui::Button::new("卸载锁设置"))
                                .clicked()
                            {
                                action = Some(Job::UninstallLockQuery {
                                    adb,
                                    serial: s,
                                    pkg: pkg.clone(),
                                });
                            }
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
        if let Some(job) = metadata_request {
            self.submit(job);
        }

        ui.add_space(10.0);
        ui.separator();
        ui.label(RichText::new("Google套件管理").strong());
        ui.horizontal(|ui| {
            let mut checks = self.google_checks;
            let mut all = checks.iter().all(|v| *v);
            if ui.checkbox(&mut all, "全选").changed() {
                checks = [all; 18];
            }
            if ui
                .add_enabled(!locked, egui::Button::new("启用所选"))
                .clicked()
            {
                google_enable = true;
            }
            if ui
                .add_enabled(!locked, egui::Button::new("禁用所选"))
                .clicked()
            {
                google_disable = true;
            }
            if checks != self.google_checks {
                self.google_checks = checks;
            }
        });
        ui.add_space(4.0);
        egui::Grid::new("google_packages_grid")
            .num_columns(6)
            .spacing([18.0, 4.0])
            .show(ui, |ui| {
                for (i, pkg) in GOOGLE_PACKAGES.iter().enumerate() {
                    ui.checkbox(&mut self.google_checks[i], pkg.label)
                        .on_hover_text(pkg.package);
                    if (i + 1) % 6 == 0 {
                        ui.end_row();
                    }
                }
            });
        if google_enable || google_disable {
            let packages: Vec<String> = GOOGLE_PACKAGES
                .iter()
                .enumerate()
                .filter(|(i, _)| self.google_checks[*i])
                .map(|(_, pkg)| pkg.package.to_string())
                .collect();
            if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                self.submit(Job::GoogleBatch {
                    adb,
                    serial: s,
                    packages,
                    enable: google_enable,
                });
            }
        }

        ui.add_space(10.0);
        ui.separator();
        ui.label(RichText::new("安装APK/推送文件").strong());
        let file_ready = adb_opt.is_some() && serial_opt.is_some() && !locked;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(file_ready, egui::Button::new("安装软件"))
                .clicked()
            {
                install_clicked = true;
            }
            if ui
                .add_enabled(file_ready, egui::Button::new("发送文件"))
                .clicked()
            {
                push_clicked = true;
            }
            ui.label(format!("推送目录：{}", self.settings.push_path));
            ui.label(format!(
                "允许降级安装：{}",
                if self.settings.allow_downgrade { "开" } else { "关" }
            ));
        });
        if install_clicked {
            match file_dialog::pick_files(
                "选择APK",
                FileFilter {
                    label: "Android安装包",
                    pattern: "*.apk",
                },
                true,
            ) {
                Ok(paths) if !paths.is_empty() => {
                    if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                        let paths: Vec<String> = paths
                            .into_iter()
                            .map(|p| p.to_string_lossy().into_owned())
                            .collect();
                        let bypass_low_sdk = self
                            .overview
                            .as_ref()
                            .and_then(|o| o.sdk.parse::<u32>().ok())
                            .map(|sdk| sdk > 33)
                            .unwrap_or(false);
                        self.submit(Job::InstallBatch {
                            adb,
                            serial: s,
                            paths,
                            downgrade: self.settings.allow_downgrade,
                            bypass_low_sdk,
                            log_path: self.log_file_path(),
                        });
                    }
                }
                Ok(_) => {}
                Err(e) => self.set_error(e),
            }
        }
        if push_clicked {
            match file_dialog::pick_files(
                "选择文件",
                FileFilter {
                    label: "所有文件",
                    pattern: "*.*",
                },
                true,
            ) {
                Ok(paths) if !paths.is_empty() => {
                    if let (Some(adb), Some(s)) = (adb_opt.clone(), serial_opt.clone()) {
                        let paths: Vec<String> = paths
                            .into_iter()
                            .map(|p| p.to_string_lossy().into_owned())
                            .collect();
                        self.submit(Job::PushBatch {
                            adb,
                            serial: s,
                            paths,
                            remote_dir: self.settings.push_path.clone(),
                            log_path: self.log_file_path(),
                        });
                    }
                }
                Ok(_) => {}
                Err(e) => self.set_error(e),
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
        ui.label(RichText::new("顯示密度").strong());
        let width = original_ops::display_width_from_size(&st.wm_size);
        if let (Some(w), Ok(current_dpi)) = (
            width,
            st.wm_density.trim().parse::<u32>(),
        ) {
            if let Some(dp) = original_ops::dpi_to_dp(w, current_dpi) {
                ui.label(format!(
                    "顯示密度(DPI)：{current_dpi}   最小寬度(dp)：{dp}"
                ));
            }
        }
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("density_unit")
                .selected_text(if self.density_unit_dp { "dp" } else { "DPI" })
                .width(76.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.density_unit_dp, false, "DPI");
                    ui.selectable_value(&mut self.density_unit_dp, true, "dp");
                });
            ui.add(
                egui::TextEdit::singleline(&mut self.density_input)
                    .hint_text(if self.density_unit_dp { "dp" } else { "DPI" })
                    .desired_width(120.0),
            );
            let input_value = self.density_input.trim().parse::<u32>().ok();
            let target_dpi = if self.density_unit_dp {
                input_value.and_then(|dp| width.and_then(|w| original_ops::dp_to_dpi(w, dp)))
            } else {
                input_value.filter(|dpi| *dpi > 0)
            };
            if ui
                .add_enabled(target_dpi.is_some(), egui::Button::new("修改"))
                .clicked()
            {
                if let Some(dpi) = target_dpi {
                    if let Some(job) = make_shell(
                        adb_opt.clone(),
                        serial_opt.clone(),
                        format!("wm density {dpi}"),
                        ActionKind::Display,
                        "套用顯示密度",
                    ) {
                        let message = if self.density_unit_dp {
                            format!(
                                "確定要把顯示密度換算為 {dpi} dpi（{} dp）嗎？（可用「重置密度」還原）",
                                self.density_input.trim()
                            )
                        } else {
                            format!(
                                "確定要把顯示密度改為 {dpi} dpi 嗎？（可用「重置密度」還原）"
                            )
                        };
                        confirm_req = Some(ConfirmRequest { message, job });
                    }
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
        ui.label(RichText::new("按鍵模擬").strong());
        ui.horizontal_wrapped(|ui| {
            let can_keys = !self.input_busy;
            for (label, cmd) in [
                ("主页", "input keyevent 3"),
                ("返回", "input keyevent 4"),
                ("多任务", "input keyevent 187"),
                ("静音", "input keyevent 164"),
                ("音量+", "input keyevent 24"),
                ("音量-", "input keyevent 25"),
            ] {
                if ui
                    .add_enabled(can_keys, egui::Button::new(label))
                    .clicked()
                {
                    if let (Some(adb), Some(serial)) =
                        (adb_opt.clone(), serial_opt.clone())
                    {
                        action = Some(Job::Shell {
                            adb,
                            serial,
                            cmd: cmd.to_string(),
                            kind: ActionKind::Other,
                            label: label.to_string(),
                        });
                    }
                }
            }
            let lock = ui
                .add_enabled(can_keys, egui::Button::new("锁屏"))
                .on_hover_text("左键：电源键；右键：关机菜单（长按电源键）");
            if lock.clicked() {
                if let (Some(adb), Some(serial)) = (adb_opt.clone(), serial_opt.clone()) {
                    action = Some(Job::Shell {
                        adb,
                        serial,
                        cmd: "input keyevent 26".to_string(),
                        kind: ActionKind::Other,
                        label: "电源键".to_string(),
                    });
                }
            }
            if lock.secondary_clicked() {
                if let (Some(adb), Some(serial)) = (adb_opt.clone(), serial_opt.clone()) {
                    action = Some(Job::Shell {
                        adb,
                        serial,
                        cmd: "input keyevent --longpress KEYCODE_POWER".to_string(),
                        kind: ActionKind::Other,
                        label: "关机菜单".to_string(),
                    });
                }
            }
            let shot = ui
                .add_enabled(can_keys, egui::Button::new("截屏"))
                .on_hover_text("左键：手机端截屏；右键：打开 Screenshots 目录");
            if shot.clicked() {
                if let (Some(adb), Some(serial)) = (adb_opt.clone(), serial_opt.clone()) {
                    let filename = format!("{}.png", crate::local_time::screenshot_timestamp());
                    action = Some(Job::PhoneScreenshot {
                        adb,
                        serial,
                        filename,
                        push_to_pc: self.settings.push_to_pc,
                        delete_after: self.settings.push_to_pc_delete,
                        dest_dir: self.screenshots_dir.display().to_string(),
                    });
                }
            }
            if shot.secondary_clicked() {
                let _ = std::fs::create_dir_all(&self.screenshots_dir);
                let _ = script_gen::open_url(&self.screenshots_dir.display().to_string());
            }
            if ui
                .add_enabled(can_keys, egui::Button::new("進階截圖預覽"))
                .on_hover_text("Rust 額外功能：以 adb exec-out 擷取並在視窗內預覽 PNG")
                .clicked()
            {
                self.show_screenshot_window = true;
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
        let mut power_request: Option<Job> = None;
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
            let mut want_power = self.battery_stats_record_power;
            let power_resp = ui.add_enabled(
                !self.battery_power_enabling,
                egui::Checkbox::new(
                    &mut want_power,
                    "記錄充電功率（需 com.jamcz.powerdumper）",
                ),
            );
            if power_resp.changed() {
                if want_power {
                    if let Some(serial) = serial_opt.as_deref() {
                        if !serial.contains(':') {
                            self.battery_stats_record_power = false;
                            self.set_error("切换连接模式：请使用无线调试连接");
                        } else if let Some(adb) = adb_opt.clone() {
                            self.battery_power_enabling = true;
                            power_request = Some(Job::PowerdumperEnable {
                                adb,
                                serial: serial.to_string(),
                            });
                        }
                    } else {
                        self.battery_stats_record_power = false;
                    }
                } else {
                    self.battery_stats_record_power = false;
                }
            }
            if self.battery_power_enabling {
                ui.spinner();
            }
            let btn_text = if self.battery_stats_active { "停止" } else { "开始" };
            if ui.button(btn_text).clicked() {
                toggle_stats = true;
            }
            if self.battery_stats_loading {
                ui.spinner();
            }
        });
        if let Some(job) = power_request {
            self.submit(job);
        }
        ui.label(
            RichText::new(if self.battery_stats_record_power {
                "时间, 电量, 温度, 功率"
            } else {
                "时间, 电量, 温度"
            })
            .small()
            .weak(),
        );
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

    fn enter_scripts_tab(&mut self, ctx: &egui::Context) {
        self.script_selected = None;
        self.script_text = "未选择脚本".to_string();
        self.script_focus_pending = false;
        self.script_editor_selection = (0, 0);
        self.set_script_cursor(ctx, 0);
        self.refresh_script_files();
        if !self.settings.ass_help {
            self.show_ass_help = true;
            let _ = script_gen::open_url("https://www.bilibili.com/video/BV1RS4y1D7zg/");
            self.settings.ass_help = true;
            let _ = save_settings(&self.settings);
        }
    }

    fn refresh_script_files(&mut self) {
        match script_gen::list_scripts(&self.script_dir) {
            Ok(files) => self.script_files = files,
            Err(e) => self.set_error(e),
        }
    }

    fn set_script_cursor(&mut self, ctx: &egui::Context, char_index: usize) {
        let id = script_editor_id();
        let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(char_index),
        )));
        state.store(ctx, id);
        self.script_editor_selection = (char_index, char_index);
    }

    fn load_script_file(&mut self, ctx: &egui::Context, name: &str) {
        match script_gen::read_script(&self.script_dir, name) {
            Ok(text) => {
                self.script_selected = Some(name.to_string());
                self.script_text = text;
                let end = self.script_text.chars().count();
                self.set_script_cursor(ctx, end);
                self.script_focus_pending = true;
                self.set_status(format!("已載入腳本：{name}"));
            }
            Err(e) => self.set_error(e),
        }
    }

    fn insert_script_fragment(&mut self, ctx: &egui::Context, fragment: &str) -> bool {
        if self.script_selected.is_none() {
            self.set_error("请先选择脚本");
            return false;
        }
        let (start, end) = self.script_editor_selection;
        let (new_text, caret) = replace_char_range(&self.script_text, start, end, fragment);
        self.script_text = new_text;
        self.set_script_cursor(ctx, caret);
        self.script_focus_pending = true;
        true
    }

    fn save_and_run_script(&mut self) {
        let Some(name) = self.script_selected.clone() else {
            self.set_error("请先选择脚本");
            return;
        };
        match script_gen::write_script(&self.script_dir, &name, &self.script_text)
            .and_then(|path| script_gen::launch_bat(&path))
        {
            Ok(()) => self.set_status("已启动"),
            Err(e) => self.set_error(e),
        }
    }

    fn script_serial(&self) -> String {
        self.selected_serial.clone().unwrap_or_default()
    }

    fn log_file_path(&self) -> String {
        self.log_dir.join("file.txt").display().to_string()
    }

    fn submit_pointer_location(&mut self, enable: bool) {
        if let (Some(adb), Some(serial)) = (self.adb_resolved.clone(), self.selected_serial.clone()) {
            let label = if enable {
                "开启指针坐标"
            } else {
                "关闭指针坐标"
            };
            self.submit(Job::Shell {
                adb,
                serial,
                cmd: pointer_location_command(enable),
                kind: ActionKind::Other,
                label: label.to_string(),
            });
        }
    }

    fn ui_nolevel(&mut self, ui: &mut egui::Ui) {
        let can = self.can_operate();
        let mut reload = false;
        let mut apply_job: Option<Job> = None;
        let mut confirm_req: Option<ConfirmRequest> = None;
        ui.horizontal(|ui| {
            ui.heading("无级调节");
            if ui.button("重新读取").clicked() {
                reload = true;
            }
            if self.display_loading {
                ui.spinner();
            }
        });
        if reload {
            self.load_display();
        }
        if !can {
            ui.label("請先連接在線裝置，或到「設定」確認 adb 路徑有效。");
            return;
        }
        let Some(state) = self.display.clone() else {
            ui.label("尚未成功讀取調節設定；請按「重新读取」。");
            return;
        };
        let pointer_down = ui.input(|i| i.pointer.primary_down());

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("锁屏时间").strong());
            let now = state
                .screen_timeout_ms
                .map(original_ops::format_timeout_seconds)
                .unwrap_or_else(|| "未知".to_string());
            ui.label(format!("当前锁屏时间：{now} s"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.nolevel_lock_secs)
                        .hint_text("自动锁屏时间(s)")
                        .desired_width(180.0),
                );
                if ui.button("修改").clicked() {
                    let text = self.nolevel_lock_secs.trim().to_string();
                    match text.parse::<f64>() {
                        Ok(secs) if secs.is_finite() && secs >= 0.0 => {
                            let ms = (secs * 1000.0).round() as u64;
                            if let (Some(adb), Some(serial)) =
                                (self.adb_resolved.clone(), self.selected_serial.clone())
                            {
                                confirm_req = Some(ConfirmRequest {
                                    message: format!("修改自动锁屏时间为 {text}s ?"),
                                    job: Job::Shell {
                                        adb,
                                        serial,
                                        cmd: format!("settings put system screen_off_timeout {ms}"),
                                        kind: ActionKind::NoLevel,
                                        label: format!("已修改自动锁屏时间为 {text}s"),
                                    },
                                });
                            }
                        }
                        _ => self.set_error("锁屏时间必须是数字"),
                    }
                }
            });
        });

        ui.add_space(8.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("动画速度").strong());
            ui.label(RichText::new("0      1x      2x      3x      4x").small().weak());

            let mut win = self.nolevel_window;
            let resp = ui.add(
                egui::Slider::new(&mut win, 0..=100)
                    .text("窗口")
                    .step_by(1.0),
            );
            if resp.changed() {
                self.nolevel_window = win;
            }
            let current_win = (state.window_scale / 0.04).round().clamp(0.0, 100.0) as u32;
            ui.label(format!(
                "窗口：{}x    设定：{}x",
                original_ops::format_slider_scale(current_win),
                original_ops::format_slider_scale(win)
            ));
            if resp.drag_stopped() || (resp.changed() && !pointer_down) {
                self.nolevel_window = win;
                let value = original_ops::format_slider_scale(win);
                if let (Some(adb), Some(serial)) =
                    (self.adb_resolved.clone(), self.selected_serial.clone())
                {
                    apply_job = Some(Job::Shell {
                        adb,
                        serial,
                        cmd: format!("settings put global window_animation_scale {value}"),
                        kind: ActionKind::NoLevel,
                        label: format!("窗口动画倍数：{value}x"),
                    });
                }
            }

            let mut trans = self.nolevel_transition;
            let resp = ui.add(
                egui::Slider::new(&mut trans, 0..=100)
                    .text("过渡")
                    .step_by(1.0),
            );
            if resp.changed() {
                self.nolevel_transition = trans;
            }
            let current_trans = (state.transition_scale / 0.04).round().clamp(0.0, 100.0) as u32;
            ui.label(format!(
                "过渡：{}x    设定：{}x",
                original_ops::format_slider_scale(current_trans),
                original_ops::format_slider_scale(trans)
            ));
            if resp.drag_stopped() || (resp.changed() && !pointer_down) {
                self.nolevel_transition = trans;
                let value = original_ops::format_slider_scale(trans);
                if let (Some(adb), Some(serial)) =
                    (self.adb_resolved.clone(), self.selected_serial.clone())
                {
                    apply_job = Some(Job::Shell {
                        adb,
                        serial,
                        cmd: format!("settings put global transition_animation_scale {value}"),
                        kind: ActionKind::NoLevel,
                        label: format!("过渡动画倍数：{value}x"),
                    });
                }
            }

            let mut anim = self.nolevel_animator;
            let resp = ui.add(
                egui::Slider::new(&mut anim, 0..=100)
                    .text("程序")
                    .step_by(1.0),
            );
            if resp.changed() {
                self.nolevel_animator = anim;
            }
            let current_anim = (state.animator_scale / 0.04).round().clamp(0.0, 100.0) as u32;
            ui.label(format!(
                "程序：{}x    设定：{}x",
                original_ops::format_slider_scale(current_anim),
                original_ops::format_slider_scale(anim)
            ));
            if resp.drag_stopped() || (resp.changed() && !pointer_down) {
                self.nolevel_animator = anim;
                let value = original_ops::format_slider_scale(anim);
                if let (Some(adb), Some(serial)) =
                    (self.adb_resolved.clone(), self.selected_serial.clone())
                {
                    apply_job = Some(Job::Shell {
                        adb,
                        serial,
                        cmd: format!("settings put global animator_duration_scale {value}"),
                        kind: ActionKind::NoLevel,
                        label: format!("程序动画倍数：{value}x"),
                    });
                }
            }
            ui.label(
                RichText::new(
                    "原版 Window 动画滑桿因事件重载为空而不生效；本版已修正为与过渡／程序滑桿相同的即时套用。",
                )
                .small()
                .weak(),
            );
        });

        ui.add_space(8.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("字体大小倍数").strong());
            let current_font = (state.font_scale / 0.04).round().clamp(0.0, 100.0) as u32;
            ui.label(format!(
                "当前倍数：{}x",
                original_ops::format_slider_scale(current_font)
            ));
            let mut font = self.nolevel_font;
            let resp = ui.add(
                egui::Slider::new(&mut font, 0..=100)
                    .text("缩放")
                    .step_by(1.0),
            );
            if resp.changed() {
                self.nolevel_font = font;
            }
            let value = original_ops::format_slider_scale(font);
            ui.label(format!("设定倍数：{value}x"));
            if resp.drag_stopped() || (resp.changed() && !pointer_down) {
                self.nolevel_font = font;
                if let (Some(adb), Some(serial)) =
                    (self.adb_resolved.clone(), self.selected_serial.clone())
                {
                    apply_job = Some(Job::Shell {
                        adb,
                        serial,
                        cmd: format!("settings put system font_scale {value}"),
                        kind: ActionKind::NoLevel,
                        label: format!("设定倍数：{value}x"),
                    });
                }
            }
        });

        if let Some(job) = apply_job {
            self.submit(job);
        }
        if let Some(c) = confirm_req {
            self.confirm = Some(c);
        }
    }

    fn ui_scripts(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut save_run = false;
        ui.horizontal(|ui| {
            ui.heading("自动化控机脚本");
            if ui
                .add_enabled(self.script_selected.is_some(), egui::Button::new("保存并运行"))
                .clicked()
            {
                save_run = true;
            }
        });
        if save_run {
            self.save_and_run_script();
        }
        ui.add_space(4.0);
        let available_h = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(236.0, available_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(236.0);
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_width(220.0);
                        ui.label(RichText::new("脚本选择").strong());
                        ui.horizontal(|ui| {
                            if ui.button("刷新").clicked() {
                                self.refresh_script_files();
                            }
                            if ui.button("新建").clicked() {
                                self.script_new_time = script_gen::now_local_datetime();
                                self.show_new_script = true;
                            }
                        });
                        ui.separator();
                        if self.script_files.is_empty() {
                            ui.label(RichText::new("（Script 目录为空）").weak());
                        }
                        egui::ScrollArea::vertical()
                            .id_salt("script_file_list")
                            .max_height((available_h - 130.0).max(180.0))
                            .show(ui, |ui| {
                                for name in self.script_files.clone() {
                                    let selected = self.script_selected.as_deref() == Some(name.as_str());
                                    if ui
                                        .add(egui::SelectableLabel::new(selected, &name))
                                        .clicked()
                                        && !selected
                                    {
                                        self.load_script_file(&ctx, &name);
                                    }
                                }
                            });
                    });
                },
            );
            ui.add_space(8.0);
            ui.separator();
            ui.vertical(|ui| {
                ui.set_min_width(ui.available_width());
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("插入脚本").strong());
                    let can_insert = self.script_selected.is_some();
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(can_insert, egui::Button::new("脚本控制"))
                            .clicked()
                        {
                            self.show_run_ctl = true;
                        }
                        if ui
                            .add_enabled(can_insert, egui::Button::new("系统控制"))
                            .clicked()
                        {
                            self.show_sys_ctl = true;
                        }
                        if ui
                            .add_enabled(can_insert, egui::Button::new("软件控制"))
                            .clicked()
                        {
                            self.show_soft_sim = true;
                        }
                        if ui
                            .add_enabled(can_insert, egui::Button::new("按键模拟"))
                            .clicked()
                        {
                            self.show_key_sim = true;
                        }
                        if ui
                            .add_enabled(can_insert, egui::Button::new("触摸模拟"))
                            .clicked()
                        {
                            self.show_touch_sim = true;
                        }
                        ui.add_enabled_ui(can_insert, |ui| {
                            ui.checkbox(&mut self.script_auto_delay, "自动延时");
                        });
                    });
                    ui.label(
                        RichText::new(
                            "“保存并运行”会把当前内容以 UTF-8 无 BOM 写回 Script 目录，并交给 Windows cmd.exe 执行。",
                        )
                        .small()
                        .weak(),
                    );
                });
                ui.add_space(4.0);
                ui.label(RichText::new("脚本编辑区").strong());
                if self.script_selected.is_some() {
                    let output = egui::TextEdit::multiline(&mut self.script_text)
                        .id(script_editor_id())
                        .code_editor()
                        .desired_rows(19)
                        .desired_width(f32::INFINITY)
                        .show(ui);
                    if let Some(range) = output.cursor_range.as_ref() {
                        let range = range.as_sorted_char_range();
                        self.script_editor_selection = (range.start, range.end);
                    }
                    if self.script_focus_pending {
                        output.response.request_focus();
                        self.script_focus_pending = false;
                    }
                } else {
                    let mut placeholder = "未选择脚本".to_string();
                    ui.add_enabled(
                        false,
                        egui::TextEdit::multiline(&mut placeholder)
                            .id(script_editor_id())
                            .code_editor()
                            .desired_rows(19)
                            .desired_width(f32::INFINITY),
                    );
                }
            });
        });
    }

    fn script_helper_windows(&mut self, ctx: &egui::Context) {
        self.window_ass_help(ctx);
        self.window_new_script(ctx);
        self.window_key_sim(ctx);
        self.window_run_control(ctx);
        self.window_software_control(ctx);
        self.window_system_control(ctx);
        self.window_touch_control(ctx);
    }

    fn uninstall_warning_window(&mut self, ctx: &egui::Context) {
        let Some(flow) = self.system_uninstall.clone() else {
            return;
        };
        let mut advance = false;
        let mut cancel = false;
        let mut confirm = false;
        let title = match flow.stage {
            0 => "警告",
            1 => "警告！",
            _ => "最后一次警告！",
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(460.0)
            .show(ctx, |ui| match flow.stage {
                0 => {
                    ui.label(format!(
                        "检测到 {} 为系统软件！\n卸载系统软件可能导致无法开机！建议使用[禁用]功能，效果相同。",
                        flow.pkg
                    ));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("坚持卸载").clicked() {
                            advance = true;
                        }
                        if ui.button("取消").clicked() {
                            cancel = true;
                        }
                    });
                }
                1 => {
                    ui.label("警告！\n若无法开机，您可能需要清除手机全部数据，且懂得如何刷机救砖！");
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui
                            .button("我是老手，已备份数据且有丰富的玩机救砖经验")
                            .clicked()
                        {
                            advance = true;
                        }
                        if ui.button("取消").clicked() {
                            cancel = true;
                        }
                    });
                }
                _ => {
                    ui.label("最后一次警告！\n继续则代表您同意承担全部责任，一切后果与作者和软件无关！");
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("取消").clicked() {
                            cancel = true;
                        }
                        if ui.button("同意，一切后果由我个人承担").clicked() {
                            confirm = true;
                        }
                    });
                }
            });
        if cancel {
            self.system_uninstall = None;
            return;
        }
        if advance {
            self.system_uninstall = Some(SystemUninstallFlow {
                pkg: flow.pkg,
                stage: flow.stage + 1,
            });
            return;
        }
        if confirm {
            self.system_uninstall = None;
            if let (Some(adb), Some(serial)) =
                (self.adb_resolved.clone(), self.selected_serial.clone())
            {
                self.submit(Job::SmartUninstall {
                    adb,
                    serial,
                    pkg: flow.pkg,
                    kind: UninstallKind::System,
                });
            }
        }
    }

    fn screenshot_window(&mut self, ctx: &egui::Context) {
        if !self.show_screenshot_window {
            return;
        }
        let mut open = self.show_screenshot_window;
        egui::Window::new("截圖預覽（Rust 額外功能）")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(760.0)
            .show(ctx, |ui| {
                self.ui_screenshot(ui);
            });
        self.show_screenshot_window = open;
    }

    fn batch_dialog_window(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.batch_dialog.clone() else {
            return;
        };
        let mut open = true;
        let mut close = false;
        let mut open_log = false;
        egui::Window::new(&dialog.title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .show(ctx, |ui| {
                ui.label(&dialog.message);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if dialog.log_path.is_some() && ui.button("查看日志").clicked() {
                        open_log = true;
                    }
                    if ui.button("确定").clicked() {
                        close = true;
                    }
                });
            });
        if open_log {
            if let Some(path) = &dialog.log_path {
                let _ = script_gen::open_url(path);
            }
        }
        if close || !open {
            self.batch_dialog = None;
        }
    }

    fn window_ass_help(&mut self, ctx: &egui::Context) {
        if !self.show_ass_help {
            return;
        }
        let mut open = self.show_ass_help;
        let mut close = false;
        egui::Window::new("提示")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(320.0)
            .show(ctx, |ui| {
                ui.label("初次使用请观看视频教程");
                ui.add_space(8.0);
                if ui.button("去观看且不再提示").clicked() {
                    close = true;
                }
            });
        self.show_ass_help = open && !close;
    }

    fn window_new_script(&mut self, ctx: &egui::Context) {
        if !self.show_new_script {
            return;
        }
        let mut open = self.show_new_script;
        let mut close = false;
        egui::Window::new("新建脚本")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .show(ctx, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.script_new_name)
                        .hint_text("名称")
                        .desired_width(320.0),
                );
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.script_new_author)
                        .hint_text("作者")
                        .desired_width(320.0),
                );
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.script_new_time)
                        .hint_text("时间")
                        .desired_width(320.0),
                );
                ui.add_space(8.0);
                if ui.button("创建").clicked() {
                    match script_gen::create_script(
                        &self.script_dir,
                        &self.script_new_name,
                        &self.script_new_author,
                        &self.script_new_time,
                    ) {
                        Ok(_) => {
                            self.set_status("已在Script目录下保存了脚本！");
                            self.refresh_script_files();
                            close = true;
                        }
                        Err(e) => self.set_error(e),
                    }
                }
            });
        self.show_new_script = open && !close;
    }

    fn window_key_sim(&mut self, ctx: &egui::Context) {
        if !self.show_key_sim {
            return;
        }
        let mut open = self.show_key_sim;
        let mut close = false;
        let can_insert = self.script_selected.is_some();
        let serial = self.script_serial();
        let auto_delay = self.script_auto_delay;
        egui::Window::new("按键模拟")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (label, key) in [
                        ("主页", KeySim::Home),
                        ("返回", KeySim::Back),
                        ("多任务", KeySim::Recent),
                        ("锁屏", KeySim::Lock),
                        ("截屏", KeySim::Screenshot),
                        ("静音", KeySim::Mute),
                    ] {
                        if ui
                            .add_enabled(can_insert, egui::Button::new(label))
                            .clicked()
                        {
                            let fragment = key_fragment(&serial, key, auto_delay);
                            if self.insert_script_fragment(ctx, &fragment) {
                                close = true;
                            }
                        }
                    }
                });
            });
        self.show_key_sim = open && !close;
    }

    fn window_run_control(&mut self, ctx: &egui::Context) {
        if !self.show_run_ctl {
            return;
        }
        let mut open = self.show_run_ctl;
        let mut close = false;
        let can_insert = self.script_selected.is_some();
        let auto_delay = self.script_auto_delay;
        egui::Window::new("运行控制")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(390.0)
            .show(ctx, |ui| {
                ui.label("延时");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.run_ctl_delay)
                            .hint_text("延时")
                            .desired_width(120.0),
                    );
                    if ui
                        .add_enabled(can_insert, egui::Button::new("确定"))
                        .clicked()
                    {
                        let fragment = delay_fragment(&self.run_ctl_delay);
                        if self.insert_script_fragment(ctx, &fragment) {
                            close = true;
                        }
                    }
                });
                ui.add_space(10.0);
                ui.separator();
                ui.label("循环");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.run_ctl_var)
                            .hint_text("变量名")
                            .desired_width(110.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.run_ctl_count)
                            .hint_text("循环次数")
                            .desired_width(110.0),
                    );
                    if ui
                        .add_enabled(can_insert, egui::Button::new("确定"))
                        .clicked()
                    {
                        let parsed = if self.run_ctl_count.trim().is_empty() {
                            Ok(0i64)
                        } else {
                            self.run_ctl_count.trim().parse::<i64>()
                        };
                        match parsed {
                            Ok(count) => match loop_fragment(&self.run_ctl_var, count, auto_delay) {
                                Ok(fragment) => {
                                    if self.insert_script_fragment(ctx, &fragment) {
                                        close = true;
                                    }
                                }
                                Err(e) => self.set_error(e),
                            },
                            Err(_) => self.set_error("循环次数必须是整数"),
                        }
                    }
                });
            });
        self.show_run_ctl = open && !close;
    }

    fn window_software_control(&mut self, ctx: &egui::Context) {
        if !self.show_soft_sim {
            return;
        }
        let mut open = self.show_soft_sim;
        let mut close = false;
        let can_insert = self.script_selected.is_some();
        let serial = self.script_serial();
        let auto_delay = self.script_auto_delay;
        const ACTIONS: [SoftwareAction; 4] = [
            SoftwareAction::Launch,
            SoftwareAction::StartActivity,
            SoftwareAction::ForceStop,
            SoftwareAction::Uninstall,
        ];
        egui::Window::new("软件控制")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(390.0)
            .show(ctx, |ui| {
                egui::ComboBox::from_id_salt("script_soft_action")
                    .selected_text(ACTIONS[self.soft_action].label())
                    .width(200.0)
                    .show_ui(ui, |ui| {
                        for (idx, action) in ACTIONS.iter().enumerate() {
                            ui.selectable_value(&mut self.soft_action, idx, action.label());
                        }
                    });
                ui.add_space(6.0);
                let hint = if self.soft_action == 1 { "包名/活动" } else { "包名" };
                ui.add(
                    egui::TextEdit::singleline(&mut self.soft_pkg)
                        .hint_text(hint)
                        .desired_width(320.0),
                );
                ui.add_space(8.0);
                if ui
                    .add_enabled(can_insert, egui::Button::new("确定"))
                    .clicked()
                {
                    let fragment = software_fragment(
                        &serial,
                        ACTIONS[self.soft_action.min(ACTIONS.len() - 1)],
                        &self.soft_pkg,
                        auto_delay,
                    );
                    if self.insert_script_fragment(ctx, &fragment) {
                        close = true;
                    }
                }
            });
        self.show_soft_sim = open && !close;
    }

    fn window_system_control(&mut self, ctx: &egui::Context) {
        if !self.show_sys_ctl {
            return;
        }
        let mut open = self.show_sys_ctl;
        let mut close = false;
        let can_insert = self.script_selected.is_some();
        let serial = self.script_serial();
        let clock_seconds = self.sysui_clock_seconds;
        egui::Window::new("系统控制")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(480.0)
            .show(ctx, |ui| {
                ui.label("重启");
                ui.horizontal_wrapped(|ui| {
                    for action in [
                        SystemAction::Poweroff,
                        SystemAction::Reboot,
                        SystemAction::Recovery,
                        SystemAction::Fastboot,
                    ] {
                        if ui
                            .add_enabled(can_insert, egui::Button::new(action.label()))
                            .clicked()
                        {
                            let fragment = system_fragment(&serial, action);
                            if self.insert_script_fragment(ctx, &fragment) {
                                close = true;
                            }
                        }
                    }
                });
                ui.add_space(8.0);
                ui.separator();
                ui.label("发送字符");
                ui.add(
                    egui::TextEdit::multiline(&mut self.sys_text)
                        .desired_rows(5)
                        .desired_width(380.0),
                );
                ui.label(
                    RichText::new(
                        "因安卓与简体中文Windows采用编码不同，导致不支持发送中文字符。仅支持英文、数字和符号",
                    )
                    .small()
                    .color(Color32::from_rgb(225, 80, 70)),
                );
                if ui
                    .add_enabled(can_insert, egui::Button::new("确定"))
                    .clicked()
                {
                    let fragment = input_text_fragment(&serial, &self.sys_text, clock_seconds);
                    if self.insert_script_fragment(ctx, &fragment) {
                        close = true;
                    }
                }
            });
        self.show_sys_ctl = open && !close;
    }

    fn window_touch_control(&mut self, ctx: &egui::Context) {
        if !self.show_touch_sim {
            return;
        }
        let mut open = self.show_touch_sim;
        let mut close = false;
        let mut pointer_command: Option<bool> = None;
        let can_insert = self.script_selected.is_some();
        let can_device = self.can_operate();
        let serial = self.script_serial();
        let auto_delay = self.script_auto_delay;
        let clock_seconds = self.sysui_clock_seconds;
        egui::Window::new("触摸模拟")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.label("单击");
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("script_touch_mode")
                        .selected_text(if self.touch_mode == 0 { "点击" } else { "长按" })
                        .width(76.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.touch_mode, 0, "点击");
                            ui.selectable_value(&mut self.touch_mode, 1, "长按");
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.touch_x)
                            .hint_text("横坐标")
                            .desired_width(86.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.touch_y)
                            .hint_text("纵坐标")
                            .desired_width(86.0),
                    );
                    if self.touch_mode == 1 {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.touch_ms)
                                .hint_text("延时")
                                .desired_width(86.0),
                        );
                    }
                    if ui
                        .add_enabled(can_insert, egui::Button::new("确定"))
                        .clicked()
                    {
                        let mode = if self.touch_mode == 0 {
                            TouchMode::Tap
                        } else {
                            TouchMode::LongPress
                        };
                        let fragment = touch_fragment(
                            &serial,
                            mode,
                            &self.touch_x,
                            &self.touch_y,
                            &self.touch_ms,
                            auto_delay,
                        );
                        if self.insert_script_fragment(ctx, &fragment) {
                            close = true;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(can_device, egui::Button::new("显示指针位置"))
                        .clicked()
                    {
                        pointer_command = Some(true);
                    }
                    if ui
                        .add_enabled(can_device, egui::Button::new("关闭指针位置"))
                        .clicked()
                    {
                        pointer_command = Some(false);
                    }
                });
                ui.add_space(10.0);
                ui.separator();
                ui.label("滑动");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.touch_x1)
                            .hint_text("横坐标1")
                            .desired_width(86.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.touch_y1)
                            .hint_text("纵坐标1")
                            .desired_width(86.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.touch_x2)
                            .hint_text("横坐标2")
                            .desired_width(86.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.touch_y2)
                            .hint_text("纵坐标2")
                            .desired_width(86.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.touch_swipe_ms)
                            .hint_text("延时")
                            .desired_width(86.0),
                    );
                });
                if ui
                    .add_enabled(can_insert, egui::Button::new("确定"))
                    .clicked()
                {
                    let fragment = swipe_fragment(
                        &serial,
                        &self.touch_x1,
                        &self.touch_y1,
                        &self.touch_x2,
                        &self.touch_y2,
                        &self.touch_swipe_ms,
                        clock_seconds,
                    );
                    if self.insert_script_fragment(ctx, &fragment) {
                        close = true;
                    }
                }
            });
        self.show_touch_sim = open && !close;
        if let Some(enable) = pointer_command {
            self.submit_pointer_location(enable);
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
            apply_app_theme(ctx, dark, self.settings.theme_num);
            let _ = save_settings(&self.settings);
        }
        ui.horizontal(|ui| {
            ui.label("主题配色");
            ui.label(format!("主题 {}/5", self.settings.theme_num));
            if ui.button("切换").clicked() {
                self.theme_cycle_pos = if self.theme_cycle_pos >= 5 {
                    1
                } else {
                    self.theme_cycle_pos + 1
                };
                let applied = self.theme_cycle_pos.min(5);
                self.settings.theme_num = applied;
                if self.theme_cycle_pos == 5 {
                    self.theme_cycle_pos = 0;
                }
                apply_app_theme(ctx, self.settings.dark_mode, applied);
                let _ = save_settings(&self.settings);
            }
        });
        let mut allow_dg = self.settings.allow_downgrade;
        if ui.checkbox(&mut allow_dg, "允許降級安裝（adb install -r -d；關閉時不加 -r）").changed() {
            self.settings.allow_downgrade = allow_dg;
            let _ = save_settings(&self.settings);
        }
        ui.horizontal(|ui| {
            ui.label("推送目錄");
            let mut push = self.settings.push_path.clone();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut push)
                        .hint_text("/sdcard/")
                        .desired_width(360.0),
                )
                .changed()
            {
                self.settings.push_path = push;
                let _ = save_settings(&self.settings);
            }
        });
        let mut push_pc = self.settings.push_to_pc;
        if ui.checkbox(&mut push_pc, "截屏同时推送到电脑（Screenshots 目录）").changed() {
            self.settings.push_to_pc = push_pc;
            if !push_pc {
                self.settings.push_to_pc_delete = false;
            }
            let _ = save_settings(&self.settings);
        }
        let mut push_del = self.settings.push_to_pc_delete;
        ui.add_enabled_ui(self.settings.push_to_pc, |ui| {
            if ui.checkbox(&mut push_del, "推送后删除手机内截屏").changed() {
                self.settings.push_to_pc_delete = push_del;
                let _ = save_settings(&self.settings);
            }
        });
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
            let mut start_key = if !self.settings.start_tab.is_empty() {
                self.settings.start_tab.clone()
            } else {
                TABS.get(self.settings.start_page)
                    .and_then(|(tab, _)| {
                        START_TABS
                            .iter()
                            .find(|(_, t)| t == tab)
                            .map(|(key, _)| key.to_string())
                    })
                    .unwrap_or_else(|| START_TABS[0].0.to_string())
            };
            let before = start_key.clone();
            let selected_label = START_TABS
                .iter()
                .find(|(key, _)| *key == start_key)
                .map(|(key, _)| *key)
                .unwrap_or(START_TABS[0].0);
            egui::ComboBox::from_id_salt("start_page")
                .selected_text(selected_label)
                .width(140.0)
                .show_ui(ui, |ui| {
                    for (key, _) in START_TABS.iter() {
                        ui.selectable_value(&mut start_key, key.to_string(), *key);
                    }
                });
            if start_key != before {
                if let Some((_, tab)) = START_TABS.iter().find(|(key, _)| *key == start_key) {
                    self.settings.start_tab = start_key;
                    self.settings.start_page = TABS
                        .iter()
                        .position(|(candidate, _)| candidate == tab)
                        .unwrap_or(0);
                }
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
        egui::ScrollArea::vertical()
            .id_salt("about_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.ui_about_inner(ui);
            });
    }

    fn ui_about_inner(&mut self, ui: &mut egui::Ui) {
        let mut open_url: Option<&'static str> = None;
        ui.heading("关于");
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!("搞機工具箱 Rust 版 v{}", env!("CARGO_PKG_VERSION")))
                .size(16.0)
                .strong(),
        );
        ui.label("以 Rust 重新實作的 Android ADB 桌面工具，原始 VB.NET WinForms 版本為 CzJam／Jamcz.com 的「搞机工具箱 v11.0.0」。");

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("原版版本資訊").strong());
            egui::Grid::new("about_versions")
                .num_columns(2)
                .spacing([24.0, 4.0])
                .striped(true)
                .show(ui, |ui| {
                    kv(ui, "Main", "11.0.0");
                    kv(ui, "ADB", "1.0.41(35.0.2-12147458)");
                    kv(ui, ".NET", "4.7");
                    kv(ui, "MaterialSkin2", "2.3.1");
                });
        });

        ui.add_space(8.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("免责声明").strong());
            ui.label("本工具为全安卓通用软件。使用本工具则代表您有一定玩机知识储备。\n若盲目操作导致无法开机或丢失数据则后果自负，作者不承担任何责任！");
            ui.add_space(4.0);
            ui.label("本工具永久免费。如果您通过购买获得，请立即申请退款并差评!");
            ui.label("© 2017 - 2025 @CzJam. All Rights Reserved");
        });

        ui.add_space(8.0);
        ui.label(RichText::new("开发者連結").strong());
        ui.horizontal_wrapped(|ui| {
            for (label, url) in [
                ("小红书@晨钟酱", "https://www.xiaohongshu.com/user/profile/65128621000000002402e53f"),
                ("B站@晨钟酱Official", "https://space.bilibili.com/251013709"),
                ("酷安@晨钟酱", "http://www.coolapk.com/u/630380"),
                ("抖音@晨钟酱", "https://www.douyin.com/user/MS4wLjABAAAA53ZDX2EZzNKbvqMlHq6kEPwqr7WBTrfLhvCv3gL4w8A"),
                ("jamcz.com", "https://www.jamcz.com/"),
                ("Github@CzJam", "https://github.com/CzJam"),
                ("微博@晨钟酱CzJam", "https://weibo.com/u/7439705682"),
            ] {
                if ui.link(label).clicked() {
                    open_url = Some(url);
                }
            }
        });

        ui.add_space(8.0);
        ui.separator();
        ui.label(RichText::new("關於本 Rust 重製版").strong());
        ui.label("本專案為獨立重寫，不包含原版的執行檔、資源或 adb 二進位檔；使用系統或設定指定的 adb.exe。");
        ui.label("授權：MIT + No Capture License (MITNC-1.1，SPDX：LicenseRef-MITNC-1.1)");
        if ui.link("專案首頁：https://github.com/iskshadow195563/gaoji-toolkit-rs").clicked() {
            open_url = Some("https://github.com/iskshadow195563/gaoji-toolkit-rs");
        }
        ui.add_space(8.0);
        ui.separator();
        ui.label(RichText::new("功能").strong());
        ui.label("• 裝置資訊概覽與多裝置切換、無線 ADB、Fastbootd");
        ui.label("• CPU 各核心目前頻率（按需讀取）與可用頻率表（點擊核心）");
        ui.label("• 應用程式管理：Google 18 套件批次、前景套件自動填充、保留資料卸載、軟體資訊、卸載鎖、多選安裝／推送、操作記錄");
        ui.label("• 顯示設定：解析度、DPI／dp 密度換算、原版按鍵、手機端截屏、字體縮放、動畫縮放、螢幕逾時");
        ui.label("• 無級調節：字體與動畫 0.04 步進滑桿、鎖屏秒數");
        ui.label("• 電池資訊與模擬設定（可還原）、CSV 自動統計");
        ui.label("• 系統介面：圖示黑名單、顯秒、沉浸、快捷圖示數量、圓角邊距");
        ui.label("• ADB 終端：可執行完整 adb 主機命令與 shell 指令");
        ui.label("• 控機腳本：Script\\*.bat 編輯、原版片段生成器與 cmd.exe 執行");
        ui.label("• 快速重啟：系統／Bootloader／Fastbootd／Recovery／EDL／關機");

        if let Some(url) = open_url {
            let _ = script_gen::open_url(url);
        }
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

fn script_editor_id() -> egui::Id {
    egui::Id::new("gaoji_script_editor")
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
        self.tick_foreground(ctx);
        self.tick_free_notice(ctx);
        self.maybe_load_tab();
        self.top_panel(ctx);
        self.nav_panel(ctx);
        self.maybe_show_android10_notice();
        self.maybe_show_mi_notice();
        self.central_panel(ctx);
        self.script_helper_windows(ctx);
        self.batch_dialog_window(ctx);
        self.uninstall_warning_window(ctx);
        self.screenshot_window(ctx);
        self.free_notice_window(ctx);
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

    #[test]
    fn tabs_match_original_ten_page_order() {
        assert_eq!(
            TABS,
            [
                (Tab::Overview, "設備概覽"),
                (Tab::Apps, "應用管理"),
                (Tab::Display, "顯示與系統"),
                (Tab::SystemUi, "系統介面"),
                (Tab::Battery, "電池"),
                (Tab::NoLevel, "無級調節"),
                (Tab::Scripts, "控机脚本"),
                (Tab::Terminal, "ADB 終端"),
                (Tab::Settings, "設定"),
                (Tab::About, "關於"),
            ]
        );
        for (key, tab) in START_TABS {
            let index = TABS.iter().position(|(candidate, _)| *candidate == tab).unwrap();
            assert!(index < 8, "{key} should map to one of the first 8 original pages");
        }
    }

    #[test]
    fn settings_defaults_match_original_application_settings() {
        let settings = Settings::default();
        assert!(settings.auto_fill, "original autoFill default is true");
        assert!(settings.show_android10);
        assert!(settings.show_always_free_diag);
        assert!(!settings.mi_safe_debug);
        assert!(!settings.ass_help);
        assert!(!settings.allow_downgrade);
        assert!(!settings.push_to_pc);
        assert!(!settings.push_to_pc_delete);
        assert!(!settings.clear_input);
        assert!(!settings.clear_output);
        assert_eq!(settings.push_path, "/sdcard/");
        assert_eq!(settings.theme_num, 3);
        assert_eq!(settings.start_page, 0);
    }
}
