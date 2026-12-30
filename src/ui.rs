use crate::adb::{detect_adb, resolve_adb_setting, PackageFilter};
use crate::jobs::{job_topic, run_request, ActionKind, Event, Job, Request, RequestTracker, Response};
use crate::model::{Device, DeviceOverview, DisplayState};
use eframe::egui::{self, Color32, RichText};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

const TABS: [(Tab, &str); 8] = [
    (Tab::Overview, "設備概覽"),
    (Tab::Apps, "應用管理"),
    (Tab::Display, "顯示與系統"),
    (Tab::Battery, "電池"),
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
    Battery,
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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            adb_path: String::new(),
            dark_mode: true,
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
    tab: Tab,
    overview: Option<DeviceOverview>,
    overview_loading: bool,
    cpu_freqs: Option<Vec<u32>>,
    cpu_loading: bool,
    cpu_table: Option<(u32, Vec<u32>)>,
    cpu_table_loading: bool,
    display: Option<DisplayState>,
    display_loading: bool,
    size_input: String,
    density_input: String,
    font_input: f32,
    win_anim_input: f32,
    trans_anim_input: f32,
    animator_anim_input: f32,
    timeout_input: u32,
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
            tab: Tab::Overview,
            overview: None,
            overview_loading: false,
            cpu_freqs: None,
            cpu_loading: false,
            cpu_table: None,
            cpu_table_loading: false,
            display: None,
            display_loading: false,
            size_input: String::new(),
            density_input: String::new(),
            font_input: 1.0,
            win_anim_input: 1.0,
            trans_anim_input: 1.0,
            animator_anim_input: 1.0,
            timeout_input: 60,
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
        let topic = job_topic(&job);
        let id = self.tracker.issue(topic);
        if self.job_tx.send(Request { id, topic, job }).is_ok() {
            self.pending += 1;
        } else {
            self.set_error("背景工作執行緒已停止");
        }
    }

    fn can_operate(&self) -> bool {
        self.adb_resolved.is_some() && self.selected_serial.is_some()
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
        let (Some(adb), Some(serial)) = (self.adb_resolved.clone(), self.selected_serial.clone()) else {
            return;
        };
        self.overview_loading = true;
        self.submit(Job::Overview { adb, serial });
    }

    fn load_display(&mut self) {
        let (Some(adb), Some(serial)) = (self.adb_resolved.clone(), self.selected_serial.clone()) else {
            return;
        };
        self.display_loading = true;
        self.submit(Job::Display { adb, serial });
    }

    fn load_packages(&mut self) {
        let (Some(adb), Some(serial)) = (self.adb_resolved.clone(), self.selected_serial.clone()) else {
            return;
        };
        self.packages_loading = true;
        self.packages_loaded = false;
        self.submit(Job::Packages {
            adb,
            serial,
            filter: self.package_filter,
        });
    }

    fn load_cpu_freq(&mut self) {
        let (Some(adb), Some(serial)) = (self.adb_resolved.clone(), self.selected_serial.clone()) else {
            return;
        };
        self.cpu_loading = true;
        self.cpu_table = None;
        self.submit(Job::Cpu { adb, serial });
    }

    fn load_cpu_table(&mut self, core: u32) {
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
        self.packages.clear();
        self.packages_loading = false;
        self.packages_loaded = false;
        self.selected_pkg = None;
        self.screenshot_texture = None;
        self.screenshot_dims = None;
        self.screenshot_loading = false;
        self.terminal_busy = false;
        self.terminal_output.clear();
        self.confirm = None;
    }

    fn maybe_load_tab(&mut self) {
        if self.selected_serial.is_none() {
            return;
        }
        match self.tab {
            Tab::Display => {
                if self.display.is_none() && !self.display_loading {
                    self.load_display();
                }
            }
            Tab::Apps => {
                if !self.packages_loaded && !self.packages_loading {
                    self.load_packages();
                }
            }
            Tab::Battery => {
                if self.overview.is_none() && !self.overview_loading {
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
                            self.battery_level_input = ov.battery.level.unwrap_or(80).min(100);
                            self.battery_temp_input = ov.battery.temperature_c.unwrap_or(30.0);
                            self.overview = Some(ov);
                        }
                        Err(e) => self.set_error(format!("讀取裝置資訊失敗：{e}")),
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
                            self.size_input = state.wm_size.clone();
                            self.density_input = state.wm_density.clone();
                            self.font_input = state.font_scale;
                            self.win_anim_input = state.window_scale;
                            self.trans_anim_input = state.transition_scale;
                            self.animator_anim_input = state.animator_scale;
                            self.timeout_input = (state.screen_timeout_ms / 1000).clamp(15, 1800);
                            self.display = Some(state);
                        }
                        Err(e) => self.set_error(format!("讀取顯示設定失敗：{e}")),
                    }
                }
            }
            Event::Packages { serial, filter, result } => {
                if self.selected_serial.as_deref() == Some(serial.as_str()) && filter == self.package_filter {
                    self.packages_loading = false;
                    match result {
                        Ok(pkgs) => {
                            self.packages = pkgs;
                            self.packages_loaded = true;
                            self.selected_pkg = None;
                            self.set_status(format!("已載入 {} 個套件", self.packages.len()));
                        }
                        Err(e) => self.set_error(format!("讀取套件清單失敗：{e}")),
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
                            self.terminal_output.push_str(&format!("$ {label}\n{msg}\n\n"));
                            if self.terminal_output.len() > 200_000 {
                                let tail = self.terminal_output.split_off(self.terminal_output.len() - 100_000);
                                self.terminal_output = tail;
                            }
                        }
                        ActionKind::Package => {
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
                    }
                }
                Err(e) => {
                    if kind == ActionKind::Terminal {
                        self.terminal_busy = false;
                        self.terminal_output.push_str(&format!("$ {label}\n[錯誤] {e}\n\n"));
                    }
                    self.set_error(format!("{label} 失敗：{e}"));
                }
                }
            }
            Event::Install { serial, result } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    return;
                }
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
                        .find(|d| &d.serial == s)
                        .map(|d| format!("{}　{}", d.display_model(), d.serial))
                        .unwrap_or_else(|| s.clone()),
                    None => "未連接裝置".to_string(),
                };
                egui::ComboBox::from_id_salt("device_selector")
                    .selected_text(selected_text)
                    .width(320.0)
                    .show_ui(ui, |ui| {
                        if self.devices.is_empty() {
                            ui.label("（無）");
                        }
                        for d in &self.devices {
                            let state = if d.state == "device" { "在線" } else { d.state.as_str() };
                            let label = format!("{} [{}] {}", d.display_model(), d.serial, state);
                            ui.selectable_value(&mut chosen, Some(d.serial.clone()), label);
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
            self.maybe_load_tab();
        }
    }

    fn central_panel(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Overview => self.ui_overview(ui),
            Tab::Apps => self.ui_apps(ui),
            Tab::Display => self.ui_display(ui),
            Tab::Battery => self.ui_battery(ui),
            Tab::Screenshot => self.ui_screenshot(ui),
            Tab::Terminal => self.ui_terminal(ui),
            Tab::Settings => self.ui_settings(ctx, ui),
            Tab::About => self.ui_about(ui),
        });
    }

    fn status_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                let color = if self.status_err {
                    Color32::from_rgb(255, 120, 120)
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.colored_label(color, &self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("背景工作 {}", self.pending));
                    ui.separator();
                    ui.label(match &self.adb_resolved {
                        Some(p) => format!("adb: {p}"),
                        None => "adb: 未找到".to_string(),
                    });
                });
            });
            ui.add_space(3.0);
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
        if serial_opt.is_none() || adb_opt.is_none() {
            ui.label("請先連接裝置，或到「設定」確認 adb 路徑有效。");
            return;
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
                    if ui.button("啟動（開啟主畫面）").clicked() {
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
                    if ui.button("強制停止").clicked() {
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
                    if ui.button("啟用").clicked() {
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
                        if ui.button("停用").clicked() {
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
                        if ui.button("清除資料").clicked() {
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
                        if ui.button("解除安裝（目前使用者）").clicked() {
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
                        if ui.button("解除安裝（完全）").clicked() {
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
                        if ui.button("提取 APK").clicked() {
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
        let install_ready = adb_opt.is_some() && serial_opt.is_some() && !self.install_path.trim().is_empty();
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
        if serial_opt.is_none() || adb_opt.is_none() {
            ui.label("請先連接裝置，或到「設定」確認 adb 路徑有效。");
            return;
        }
        ui.add_space(6.0);
        if let Some(st) = self.display.clone() {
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
                        let timeout_text = if st.screen_timeout_ms >= 2_000_000_000 {
                            "永不（系統最大值）".to_string()
                        } else {
                            format!("{:.0} 秒", st.screen_timeout_ms as f32 / 1000.0)
                        };
                        kv(ui, "螢幕逾時", &timeout_text);
                    });
            });
        } else {
            ui.label("按「重新讀取」取得目前顯示設定。");
        }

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
            ui.label("螢幕逾時（秒）");
            ui.add(egui::DragValue::new(&mut self.timeout_input).speed(1).range(15..=1800));
            if ui.button("套用逾時").clicked() {
                if let Some(job) = make_shell(adb_opt.clone(), serial_opt.clone(), format!("settings put system screen_off_timeout {}", self.timeout_input.saturating_mul(1000)), ActionKind::Display, "套用螢幕逾時") {
                    action = Some(job);
                }
            }
        });

        if let Some(j) = action {
            self.submit(j);
        }
        if let Some(c) = confirm_req {
            self.confirm = Some(c);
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
        if serial_opt.is_none() || adb_opt.is_none() {
            ui.label("請先連接裝置，或到「設定」確認 adb 路徑有效。");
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
        if ui.button("重置電池狀態").clicked() {
            if let Some(job) = make_shell(adb_opt.clone(), serial_opt.clone(), "dumpsys battery reset".to_string(), ActionKind::Battery, "重置電池狀態") {
                confirm_req = Some(ConfirmRequest { message: "確定要重置電池狀態嗎？".to_string(), job });
            }
        }
        if let Some(j) = action {
            self.submit(j);
        }
        if let Some(c) = confirm_req {
            self.confirm = Some(c);
        }
    }

    fn ui_screenshot(&mut self, ui: &mut egui::Ui) {
        let serial_opt = self.selected_serial.clone();
        let adb_opt = self.adb_resolved.clone();
        let can_capture = adb_opt.is_some() && serial_opt.is_some();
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
        let can_run = adb_opt.is_some() && serial_opt.is_some();
        let mut run = false;
        ui.heading("ADB 終端");
        ui.label(RichText::new("直接執行 adb -s <裝置> shell <指令>，輸出會顯示在下方。").weak());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("$ adb shell");
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.terminal_input)
                    .hint_text("例如 getprop ro.product.model")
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
                let cmd = self.terminal_input.trim().to_string();
                self.terminal_busy = true;
                self.submit(Job::Shell {
                    adb,
                    serial: s,
                    label: cmd.clone(),
                    cmd,
                    kind: ActionKind::Terminal,
                });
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
    }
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
