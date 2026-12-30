use gaoji_toolkit::adb::AdbClient;
use gaoji_toolkit::jobs::{run_job, ActionKind, Event, Job, UninstallKind};
use gaoji_toolkit::model::timeout_label;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Harness {
    dir: TempDir,
    exe: PathBuf,
    log: PathBuf,
}

fn scratch_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("it-scratch")
}

impl Harness {
    fn new(rules: Vec<Value>, default: Value) -> Self {
        let dir = scratch_root().join(format!(
            "gaoji-it-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("fake-adb.exe");
        let built_fake = env!("CARGO_BIN_EXE_fake-adb");
        fs::copy(built_fake, &exe).unwrap();
        let log = dir.join("adb.log");
        let cfg = json!({
            "log": log.display().to_string(),
            "rules": rules,
            "default": default,
        });
        fs::write(dir.join("fake_adb.json"), serde_json::to_string(&cfg).unwrap()).unwrap();
        Self {
            dir: TempDir(dir),
            exe,
            log,
        }
    }

    fn client(&self) -> AdbClient {
        AdbClient::new(self.exe.display().to_string())
    }

    fn log_text(&self) -> String {
        fs::read_to_string(&self.log).unwrap_or_default()
    }

    fn path(&self) -> &Path {
        &self.dir.0
    }
}

fn rule(contains: &str, stdout: &str) -> Value {
    json!({"contains": contains, "stdout": stdout})
}

fn battery(mut extra: Vec<Value>, default: Value) -> Harness {
    let mut rules = vec![
        rule("devices -l", "List of devices attached\r\nFAKE123\tdevice model:Pixel_9 product:husky device:husky transport_id:1\r\n\r\n"),
        rule("shell getprop", "[ro.product.brand]: [Google]\n[ro.product.model]: [Pixel 9]\n[ro.product.odm.name]: [husky_odm]\n[ro.build.version.release]: [14]\n[ro.build.version.sdk]: [34]\n[ro.product.cpu.abi]: [arm64-v8a]\n[ro.soc.model]: [Tensor G4]\n[ro.build.display.id]: [AP4A]\n[ro.build.fingerprint]: [google/husky/husky:14/AP4A:user/release-keys]\n[ro.serialno]: [FAKE123]\n"),
        rule("shell wm size", "Physical size: 1080x2400\r\n"),
        rule("shell wm density", "Physical density: 440\r\n"),
        rule(
            "dumpsys battery",
            "Current Battery Service state:\n  AC powered: false\n  USB powered: true\n  status: 2\n  level: 87\n  voltage: 4321\n  temperature: 300\n",
        ),
    ];
    rules.append(&mut extra);
    Harness::new(rules, default)
}

#[tokio::test]
async fn reads_use_direct_adb_and_parse_overview() {
    let h = battery(
        vec![
            rule(
                "scaling_cur_freq",
                "1800000\r\n1800000\r\n2400000\r\n300000\r\n",
            ),
            rule("soc0/serial_number", "0xABC123\r\n"),
            rule("uname -r", "5.15.104-android14\r\n"),
            rule("proc/uptime", "90061.20 1234.5\r\n"),
            rule("ls /dev/block", "sda\r\nsda1\r\n"),
        ],
        json!({}),
    );
    let c = h.client();
    let devs = c.devices().await.unwrap();
    assert_eq!(devs.len(), 1);
    assert_eq!(devs[0].serial, "FAKE123");
    assert_eq!(devs[0].model.as_deref(), Some("Pixel 9"));
    assert!(devs[0].is_online());

    let ov = c.overview("FAKE123").await.unwrap();
    assert_eq!(ov.brand, "Google");
    assert_eq!(ov.model, "Pixel 9");
    assert_eq!(ov.odm, "husky_odm");
    assert_eq!(ov.board_id, "0xABC123");
    assert_eq!(ov.kernel, "5.15.104-android14");
    assert_eq!(ov.uptime_secs, Some(90_061));
    assert_eq!(ov.flash_type, "UFS");
    assert_eq!(ov.android, "14");
    assert_eq!(ov.sdk, "34");
    assert_eq!(ov.wm_size, "1080x2400");
    assert_eq!(ov.wm_density, "440");
    assert_eq!(ov.battery.level, Some(87));
    assert_eq!(ov.battery.temperature_c, Some(30.0));
    assert_eq!(ov.battery.voltage_v, Some(4.321));

    let freqs = c.cpu_frequencies("FAKE123").await.unwrap();
    assert_eq!(freqs, vec![1800, 1800, 2400, 300]);

    let log = h.log_text();
    let lines: Vec<&str> = log.lines().collect();
    assert!(lines.contains(&"devices -l"), "devices args logged: {log}");
    assert!(lines.contains(&"-s FAKE123 shell getprop"), "getprop args logged: {log}");
    assert!(lines.contains(&"-s FAKE123 shell wm size"));
    assert!(lines.contains(&"-s FAKE123 shell wm density"));
    assert!(lines.contains(&"-s FAKE123 shell dumpsys battery"));
    assert!(lines.contains(&"-s FAKE123 shell cat /sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq"));
    assert!(lines.iter().all(|l| !l.contains("cmd.exe") && !l.starts_with("/c")), "no cmd wrapper: {log}");
}

#[tokio::test]
async fn cpu_frequency_table_job_reports_core_and_serial() {
    let h = battery(
        vec![rule("cpu2/cpufreq/scaling_available_frequencies", "300000 1800000 2400000 \n")],
        json!({}),
    );
    let ev = run_job(Job::CpuTable {
        adb: h.exe.display().to_string(),
        serial: "FAKE123".to_string(),
        core: 2,
    })
    .await;
    match ev {
        Event::CpuTable { serial, core, result } => {
            assert_eq!(serial, "FAKE123");
            assert_eq!(core, 2);
            assert_eq!(result.unwrap(), vec![300, 1800, 2400]);
        }
        other => panic!("unexpected event: {other:?}"),
    }
    assert!(h.log_text().contains("-s FAKE123 shell cat /sys/devices/system/cpu/cpu2/cpufreq/scaling_available_frequencies"));
}

#[tokio::test]
async fn package_display_and_battery_writes_pass_exact_arguments() {
    let h = Harness::new(vec![], json!({"stdout": "ok\r\n"}));
    let adb = h.exe.display().to_string();
    let cases: Vec<(&str, ActionKind)> = vec![
        ("pm disable-user --user 0 com.example.app", ActionKind::Package),
        ("pm enable com.example.app", ActionKind::Package),
        ("pm clear com.example.app", ActionKind::Package),
        ("pm uninstall --user 0 com.example.app", ActionKind::Package),
        ("pm uninstall com.example.app", ActionKind::Package),
        ("am force-stop com.example.app", ActionKind::Package),
        ("monkey -p com.example.app -c android.intent.category.LAUNCHER 1", ActionKind::Package),
        ("wm size 720x1600", ActionKind::Display),
        ("wm density 320", ActionKind::Display),
        ("settings put system font_scale 1.15", ActionKind::Display),
        ("dumpsys battery set level 42", ActionKind::Battery),
        ("dumpsys battery set temp 350", ActionKind::Battery),
        ("dumpsys battery reset", ActionKind::Battery),
        ("input keyevent 3", ActionKind::Other),
        ("input tap 540 1200", ActionKind::Other),
        ("input swipe 540 1800 540 600 300", ActionKind::Other),
    ];
    for (cmd, kind) in &cases {
        let ev = run_job(Job::Shell {
            adb: adb.clone(),
            serial: "FAKE123".to_string(),
            cmd: cmd.to_string(),
            kind: *kind,
            label: "test".to_string(),
        })
        .await;
        match ev {
            Event::Action { serial, label, result, .. } => {
                assert_eq!(serial, "FAKE123");
                assert_eq!(label, "test");
                assert_eq!(result.unwrap(), "ok");
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }
    let log = h.log_text();
    for (cmd, _) in &cases {
        let expected = format!("-s FAKE123 shell {cmd}");
        assert!(log.lines().any(|l| l == expected), "missing exact args: {expected}\n{log}");
    }
}

#[tokio::test]
async fn failed_write_propagates_stderr_and_nonzero_exit() {
    let h = battery(
        vec![],
        json!({"stdout": "Failure [DELETE_FAILED_DEVICE_POLICY_MANAGER]\r\n", "exit": 1}),
    );
    let ev = run_job(Job::Shell {
        adb: h.exe.display().to_string(),
        serial: "FAKE123".to_string(),
        cmd: "pm uninstall com.example.app".to_string(),
        kind: ActionKind::Package,
        label: "卸載".to_string(),
    })
    .await;
    match ev {
        Event::Action { result: Err(e), .. } => {
            assert!(e.contains("DELETE_FAILED_DEVICE_POLICY_MANAGER"), "err was: {e}");
        }
        other => panic!("expected error event, got: {other:?}"),
    }
}

#[tokio::test]
async fn install_and_extract_apk_use_expected_arguments() {
    let h = battery(
        vec![
            rule("install", "Performing Streamed Install\r\nSuccess\r\n"),
            rule("pm path com.example.app", "package:/data/app/com.example/base.apk\r\n"),
            rule("pull", "1 file pulled, 0 skipped.\r\n"),
        ],
        json!({"stdout": "unexpected\r\n"}),
    );
    let adb = h.exe.display().to_string();
    let ev = run_job(Job::Install {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        path: r"C:\tmp\app.apk".to_string(),
        downgrade: false,
        bypass_low_sdk: false,
    })
    .await;
    match ev {
        Event::Install { serial, result } => {
            assert_eq!(serial, "FAKE123");
            assert_eq!(result.unwrap(), "安裝成功");
        }
        other => panic!("unexpected event: {other:?}"),
    }

    let dest_dir = h.path().join("out").join("apk");
    let ev = run_job(Job::ExtractApk {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        pkg: "com.example.app".to_string(),
        dest_dir: dest_dir.display().to_string(),
    })
    .await;
    let expected_dest = dest_dir.join("com.example.app.apk").display().to_string();
    match ev {
        Event::ExtractApk { serial, pkg, dest, result } => {
            assert_eq!(serial, "FAKE123");
            assert_eq!(pkg, "com.example.app");
            assert_eq!(dest, expected_dest);
            assert!(result.unwrap().contains("已提取到"));
        }
        other => panic!("unexpected event: {other:?}"),
    }
    let log = h.log_text();
    assert!(log.contains("-s FAKE123 install C:\\tmp\\app.apk"), "{log}");
    assert!(log.contains("-s FAKE123 shell pm path com.example.app"), "{log}");
    assert!(
        log.contains(&format!("-s FAKE123 pull /data/app/com.example/base.apk {expected_dest}")),
        "{log}"
    );
}

#[tokio::test]
async fn failed_install_is_reported_and_bad_package_is_rejected_before_pm_path() {
    let h = battery(
        vec![],
        json!({"stdout": "Failure [INSTALL_FAILED_INVALID_APK]\r\n", "exit": 1}),
    );
    let adb = h.exe.display().to_string();
    let ev = run_job(Job::Install {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        path: "bad.apk".to_string(),
        downgrade: false,
        bypass_low_sdk: false,
    })
    .await;
    match ev {
        Event::Install { result: Err(e), .. } => assert!(e.contains("INSTALL_FAILED_INVALID_APK")),
        other => panic!("expected failed install, got {other:?}"),
    }
    let c = h.client();
    let err = c
        .extract_apk("FAKE123", "../evil", &h.path().join("evil.apk").display().to_string())
        .await
        .unwrap_err();
    assert!(err.contains("套件名稱不合法"));
    assert!(!h.log_text().contains("pm path"));
}

#[tokio::test]
async fn screenshot_job_writes_png_and_decodes_rgba() {
    let png_path = scratch_root().join(format!("gaoji-fake-shot-{}.png", std::process::id()));
    fs::create_dir_all(scratch_root()).unwrap();
    let img = image::RgbaImage::from_pixel(2, 3, image::Rgba([10, 20, 30, 255]));
    img.save(&png_path).unwrap();
    let h = battery(
        vec![json!({"contains": "screencap", "stdout_file": png_path.display().to_string()})],
        json!({}),
    );
    let dest = h.path().join("out").join("shot.png");
    let ev = run_job(Job::Screenshot {
        adb: h.exe.display().to_string(),
        serial: "FAKE123".to_string(),
        dest: dest.display().to_string(),
    })
    .await;
    match ev {
        Event::Screenshot { serial, dest: got_dest, result } => {
            assert_eq!(serial, "FAKE123");
            assert_eq!(got_dest, dest.display().to_string());
            let (w, hh, rgba) = result.unwrap();
            assert_eq!((w, hh), (2, 3));
            assert_eq!(&rgba[0..4], &[10, 20, 30, 255]);
        }
        other => panic!("unexpected event: {other:?}"),
    }
    let written = fs::read(&dest).unwrap();
    assert!(written.starts_with(&[0x89, b'P', b'N', b'G']));
    assert!(h.log_text().contains("-s FAKE123 exec-out screencap -p"));
    let _ = fs::remove_file(&png_path);
}

#[tokio::test]
async fn reboot_job_passes_mode_and_serial() {
    let h = battery(vec![], json!({}));
    let adb = h.exe.display().to_string();
    for mode in ["recovery", ""] {
        let ev = run_job(Job::Reboot {
            adb: adb.clone(),
            serial: "FAKE123".to_string(),
            mode: mode.to_string(),
        })
        .await;
        match ev {
            Event::Reboot { serial, result } => {
                assert_eq!(serial, "FAKE123");
                assert!(result.is_ok());
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }
    let log = h.log_text();
    assert!(log.lines().any(|l| l == "-s FAKE123 reboot recovery"), "{log}");
    assert!(log.lines().any(|l| l == "-s FAKE123 reboot"), "{log}");
}

#[tokio::test]
async fn timeout_kills_child_and_never_reaches_marker() {
    let marker = scratch_root().join(format!("gaoji-fake-marker-{}.txt", std::process::id()));
    fs::create_dir_all(scratch_root()).unwrap();
    let _ = fs::remove_file(&marker);
    let h = battery(
        vec![],
        json!({
            "delay_ms": 1500,
            "marker_after_delay": marker.display().to_string(),
            "stdout": "should not arrive\r\n"
        }),
    );
    let c = h.client();
    let start = Instant::now();
    let res = c.run(&["-s", "FAKE123", "shell", "sleep"], 1).await;
    let elapsed = start.elapsed();
    assert!(res.is_err(), "timeout must be an error");
    assert!(res.unwrap_err().contains("逾時"));
    assert!(elapsed >= Duration::from_millis(900), "too early: {elapsed:?}");
    assert!(elapsed < Duration::from_millis(5000), "timeout took too long under load: {elapsed:?}");
    std::thread::sleep(Duration::from_millis(900));
    assert!(!marker.exists(), "child kept running after timeout; marker was written");
    assert!(h.log_text().contains("-s FAKE123 shell sleep"));
    let _ = fs::remove_file(&marker);
}

#[tokio::test]
async fn missing_fake_adb_binary_is_an_error_not_silence() {
    let c = AdbClient::new("Z:\\definitely-missing\\adb.exe");
    let err = c.devices().await.unwrap_err();
    assert!(err.contains("無法執行 adb"), "unexpected error: {err}");
}


#[tokio::test]
async fn display_state_preserves_never_timeout_ms() {
    let h = battery(
        vec![
            rule("settings get system font_scale", "1.15\r\n"),
            rule("settings get global window_animation_scale", "0.5\r\n"),
            rule("settings get global transition_animation_scale", "0.75\r\n"),
            rule("settings get global animator_duration_scale", "0.25\r\n"),
            rule("settings get system screen_off_timeout", "2147483647\r\n"),
        ],
        json!({}),
    );
    let st = h.client().display_state("FAKE123").await.unwrap();
    assert_eq!(st.screen_timeout_ms, Some(2_147_483_647));
    assert_eq!(timeout_label(st.screen_timeout_ms.unwrap()), "永不（系統最大值）");
    assert_eq!(st.font_scale, 1.15);
    assert_eq!(st.window_scale, 0.5);
    assert_eq!(st.transition_scale, 0.75);
    assert_eq!(st.animator_scale, 0.25);
}

#[tokio::test]
async fn script_job_runs_lines_in_order_and_stops_on_first_error() {
    let h = Harness::new(
        vec![
            rule("shell wm size", "Physical size: 1080x2400\r\n"),
            rule("shell echo hi", "hi\r\n"),
        ],
        json!({"stdout": "ok\r\n"}),
    );
    let ev = run_job(Job::Script {
        adb: h.exe.display().to_string(),
        serial: "FAKE123".to_string(),
        script: "# comment line\nwm size\necho hi\n".to_string(),
        delay_ms: 0,
    })
    .await;
    match ev {
        Event::Script { serial, result } => {
            assert_eq!(serial, "FAKE123");
            let log = result.unwrap();
            assert!(log.contains("$ wm size"), "{log}");
            assert!(log.contains("Physical size: 1080x2400"), "{log}");
            assert!(log.contains("$ echo hi"), "{log}");
            assert!(log.contains("hi"), "{log}");
            assert!(!log.contains("# comment", ), "{log}");
            let wm = log.find("$ wm size").unwrap();
            let hi = log.find("$ echo hi").unwrap();
            assert!(wm < hi, "commands must run in file order: {log}");
        }
        other => panic!("unexpected event: {other:?}"),
    }
    let log = h.log_text();
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines, vec!["-s FAKE123 shell wm size", "-s FAKE123 shell echo hi"]);

    // A failing command must stop the script and never run the following line.
    let h2 = Harness::new(
        vec![rule("shell echo ok", "ok\r\n")],
        json!({"stderr": "boom\r\n", "exit": 1}),
    );
    let ev = run_job(Job::Script {
        adb: h2.exe.display().to_string(),
        serial: "FAKE123".to_string(),
        script: "echo ok\necho fail\necho never\n".to_string(),
        delay_ms: 0,
    })
    .await;
    match ev {
        Event::Script { result: Err(log), .. } => {
            assert!(log.contains("$ echo ok"), "{log}");
            assert!(log.contains("$ echo fail"), "{log}");
            assert!(log.contains("[錯誤]"), "{log}");
            assert!(log.contains("boom"), "{log}");
            assert!(!log.contains("echo never"), "script must stop on first error: {log}");
        }
        other => panic!("expected script error, got {other:?}"),
    }
    assert!(!h2.log_text().contains("echo never"));
}


#[tokio::test]
async fn display_state_marks_unparseable_timeout_as_unknown_not_zero() {
    let h = battery(
        vec![
            rule("settings get system font_scale", "1.0\r\n"),
            rule("settings get global window_animation_scale", "1.0\r\n"),
            rule("settings get global transition_animation_scale", "1.0\r\n"),
            rule("settings get global animator_duration_scale", "1.0\r\n"),
            rule("settings get system screen_off_timeout", "null\r\n"),
        ],
        json!({}),
    );
    let st = h.client().display_state("FAKE123").await.unwrap();
    assert_eq!(st.screen_timeout_ms, None, "null/non-numeric timeout must be unknown, not 0");

    let h2 = battery(
        vec![
            rule("settings get system font_scale", "1.0\r\n"),
            rule("settings get global window_animation_scale", "1.0\r\n"),
            rule("settings get global transition_animation_scale", "1.0\r\n"),
            rule("settings get global animator_duration_scale", "1.0\r\n"),
            rule("settings get system screen_off_timeout", "not-a-number\r\n"),
        ],
        json!({}),
    );
    let st2 = h2.client().display_state("FAKE123").await.unwrap();
    assert_eq!(st2.screen_timeout_ms, None);
}


#[tokio::test]
async fn system_ui_state_is_parsed_and_preserved() {
    let h = Harness::new(
        vec![
            rule("settings get secure icon_blacklist", "rotate,ime,clock,wifi,battery,alarm_clock\r\n"),
            rule("settings get secure clock_seconds", "1\r\n"),
            rule("settings get secure show_rotation_suggestions", "0\r\n"),
            rule("settings get global policy_control", "immersive.navigation=*\r\n"),
        ],
        json!({}),
    );
    let st = h.client().system_ui("FAKE123").await.unwrap();
    assert_eq!(st.icon_blacklist, "rotate,ime,clock,wifi,battery,alarm_clock");
    assert!(st.clock_seconds);
    assert!(st.hide_rotation_suggestions);
    assert_eq!(st.policy_control, "immersive.navigation=*");

    // "null" means unset in Android settings; keep it as empty, not literal "null".
    let h2 = Harness::new(
        vec![
            rule("settings get secure icon_blacklist", "null\r\n"),
            rule("settings get secure clock_seconds", "null\r\n"),
            rule("settings get secure show_rotation_suggestions", "null\r\n"),
            rule("settings get global policy_control", "null\r\n"),
        ],
        json!({}),
    );
    let st2 = h2.client().system_ui("FAKE123").await.unwrap();
    assert!(st2.icon_blacklist.is_empty());
    assert!(!st2.clock_seconds);
    assert!(!st2.hide_rotation_suggestions);
    assert!(st2.policy_control.is_empty());
}


#[tokio::test]
async fn install_downgrade_adds_dash_d_and_host_adb_command_uses_direct_args() {
    let h = Harness::new(
        vec![
            rule("install", "Success\r\n"),
            rule("devices -l", "List of devices attached\r\nFAKE123\tdevice model:Fake\r\n"),
        ],
        json!({}),
    );
    let adb = h.exe.display().to_string();
    let ev = run_job(Job::Install {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        path: "C:\\tmp\\old.apk".to_string(),
        downgrade: true,
        bypass_low_sdk: false,
    })
    .await;
    match ev {
        Event::Install { result: Ok(_), .. } => {}
        other => panic!("unexpected install event: {other:?}"),
    }
    assert!(h.log_text().lines().any(|l| l == "-s FAKE123 install -r -d C:\\tmp\\old.apk"), "{}", h.log_text());

    // Host-terminal style `adb devices -l`: args parsed from the user line are
    // executed directly against adb.exe (no cmd.exe), and output goes to Action/Terminal.
    let ev = run_job(Job::AdbCommand {
        adb,
        serial: "FAKE123".to_string(),
        args: vec!["devices".to_string(), "-l".to_string()],
        label: "adb devices -l".to_string(),
    })
    .await;
    match ev {
        Event::Action { serial, kind: ActionKind::Terminal, label, result } => {
            assert_eq!(serial, "FAKE123");
            assert_eq!(label, "adb devices -l");
            assert!(result.unwrap().contains("FAKE123"));
        }
        other => panic!("unexpected host command event: {other:?}"),
    }
}


#[tokio::test]
async fn battery_sample_reads_level_temp_and_optional_power() {
    let h = battery(
        vec![rule("com.jamcz.powerdumper", "  P=12.5W\r\n")],
        json!({}),
    );
    let c = h.client();
    let s = c.battery_sample("FAKE123", false).await.unwrap();
    assert_eq!(s.level, Some(87));
    assert_eq!(s.temp_c, Some(30.0));
    assert_eq!(s.power_w, None);

    let s = c.battery_sample("FAKE123", true).await.unwrap();
    assert_eq!(s.power_w.as_deref(), Some("12.5"));
}


#[tokio::test]
async fn original_install_flags_batch_summary_and_log_are_exact() {
    let h = Harness::new(
        vec![json!({
            "contains": "bad.apk",
            "stdout": "Failure [INSTALL_FAILED_INVALID_APK]\r\n",
            "exit": 1
        })],
        json!({"stdout": "Performing Streamed Install\r\nSuccess\r\n"}),
    );
    let adb = h.exe.display().to_string();
    let ev = run_job(Job::Install {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        path: "C:\\tmp\\app.apk".to_string(),
        downgrade: true,
        bypass_low_sdk: true,
    })
    .await;
    assert!(matches!(ev, Event::Install { result: Ok(_), .. }));
    assert!(h.log_text().contains(
        "-s FAKE123 install --bypass-low-target-sdk-block -r -d C:\\tmp\\app.apk"
    ));

    let log_path = h.path().join("Log").join("file.txt");
    let ev = run_job(Job::InstallBatch {
        adb,
        serial: "FAKE123".to_string(),
        paths: vec!["C:\\tmp\\ok.apk".to_string(), "C:\\tmp\\bad.apk".to_string()],
        downgrade: false,
        bypass_low_sdk: true,
        log_path: log_path.display().to_string(),
    })
    .await;
    match ev {
        Event::InstallBatch { result: Ok(summary), .. } => {
            assert_eq!(summary.total, 2);
            assert_eq!(summary.success, 1);
            assert!(summary.log.contains("bad.apk"));
            assert!(summary.log.contains("INSTALL_FAILED_INVALID_APK"));
        }
        other => panic!("unexpected install batch event: {other:?}"),
    }
    let log = h.log_text();
    assert!(log.contains("-s FAKE123 install --bypass-low-target-sdk-block C:\\tmp\\ok.apk"), "{log}");
    assert!(log.contains("-s FAKE123 install --bypass-low-target-sdk-block C:\\tmp\\bad.apk"), "{log}");
    let saved = fs::read_to_string(&log_path).unwrap();
    assert!(saved.contains("C:\\tmp\\bad.apk"));
    assert!(saved.contains("INSTALL_FAILED_INVALID_APK"));
}

#[tokio::test]
async fn push_batch_uses_original_remote_concatenation_and_detects_pushed() {
    let h = Harness::new(
        vec![json!({
            "contains": "bad.txt",
            "stdout": "adb: error: failed to copy bad.txt\r\n",
            "exit": 1
        })],
        json!({"stdout": "1 file pushed, 0 skipped. 0.1 MB/s\r\n"}),
    );
    let log_path = h.path().join("Log").join("file.txt");
    let ev = run_job(Job::PushBatch {
        adb: h.exe.display().to_string(),
        serial: "FAKE123".to_string(),
        paths: vec!["C:\\tmp\\ok.txt".to_string(), "C:\\tmp\\bad.txt".to_string()],
        remote_dir: "/sdcard/".to_string(),
        log_path: log_path.display().to_string(),
    })
    .await;
    match ev {
        Event::PushBatch { result: Ok(summary), .. } => {
            assert_eq!(summary.total, 2);
            assert_eq!(summary.success, 1);
            assert!(summary.log.contains("bad.txt"));
        }
        other => panic!("unexpected push batch event: {other:?}"),
    }
    let log = h.log_text();
    assert!(log.contains("-s FAKE123 push C:\\tmp\\ok.txt /sdcard/ok.txt"), "{log}");
    assert!(log.contains("-s FAKE123 push C:\\tmp\\bad.txt /sdcard/bad.txt"), "{log}");
}

#[tokio::test]
async fn google_foreground_and_wireless_jobs_use_original_commands() {
    let h = Harness::new(
        vec![
            rule("pm enable", "Package com.a new state: enabled\r\n"),
            rule("pm disable-user", "Package com.a new state: disabled-user\r\n"),
            rule(
                "dumpsys window",
                "  mCurrentFocus=Window{abc u0 com.android.settings/com.android.settings.Settings}\r\n",
            ),
            rule("ip addr", "    inet 192.168.1.50/24 scope global wlan0\r\n"),
            rule("tcpip 5555", "restarting in TCP mode port: 5555\r\n"),
            rule("connect 192.168.1.50", "connected to 192.168.1.50:5555\r\n"),
            rule("disconnect", "disconnected FAKE123\r\n"),
        ],
        json!({}),
    );
    let adb = h.exe.display().to_string();
    let ev = run_job(Job::GoogleBatch {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        packages: vec!["com.a".to_string(), "com.b".to_string()],
        enable: true,
    })
    .await;
    match ev {
        Event::GoogleBatch { enable: true, result: Ok(2), .. } => {}
        other => panic!("unexpected google event: {other:?}"),
    }
    let ev = run_job(Job::GoogleBatch {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        packages: vec!["com.a".to_string()],
        enable: false,
    })
    .await;
    assert!(matches!(ev, Event::GoogleBatch { enable: false, result: Ok(1), .. }));

    let ev = run_job(Job::Foreground {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
    })
    .await;
    match ev {
        Event::Foreground { result: Ok((pkg, act)), .. } => {
            assert_eq!(pkg, "com.android.settings");
            assert_eq!(act, "com.android.settings.Settings");
        }
        other => panic!("unexpected foreground event: {other:?}"),
    }

    let ev = run_job(Job::Wireless {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        connect: true,
    })
    .await;
    match ev {
        Event::Wireless { result: Ok(msg), .. } => assert!(msg.contains("192.168.1.50")),
        other => panic!("unexpected wireless connect event: {other:?}"),
    }
    let ev = run_job(Job::Wireless {
        adb,
        serial: "FAKE123".to_string(),
        connect: false,
    })
    .await;
    assert!(matches!(ev, Event::Wireless { result: Ok(_), .. }));

    let log = h.log_text();
    assert!(log.contains("-s FAKE123 shell pm enable com.a"), "{log}");
    assert!(log.contains("-s FAKE123 shell pm enable com.b"), "{log}");
    assert!(log.contains("-s FAKE123 shell pm disable-user com.a"), "{log}");
    assert!(!log.contains("disable-user --user 0"), "{log}");
    assert!(log.lines().any(|l| l == "tcpip 5555"), "{log}");
    assert!(log.lines().any(|l| l == "connect 192.168.1.50"), "{log}");
    assert!(log.contains("-s FAKE123 disconnect FAKE123"), "{log}");
}

#[tokio::test]
async fn extract_apk_uses_package_and_version_name_filename() {
    let h = Harness::new(
        vec![
            rule("versionName=", "    versionName=1.2.3-beta\r\n"),
            rule("pm path com.example.app", "package:/data/app/com.example/base.apk\r\n"),
            rule("pull", "1 file pulled, 0 skipped.\r\n"),
        ],
        json!({}),
    );
    let dest_dir = h.path().join("ApkExt");
    let ev = run_job(Job::ExtractApk {
        adb: h.exe.display().to_string(),
        serial: "FAKE123".to_string(),
        pkg: "com.example.app".to_string(),
        dest_dir: dest_dir.display().to_string(),
    })
    .await;
    match ev {
        Event::ExtractApk { dest, result, .. } => {
            let expected = dest_dir.join("com.example.app_1.2.3-beta.apk");
            assert_eq!(PathBuf::from(&dest), expected);
            assert!(result.unwrap().contains("已提取到"));
        }
        other => panic!("unexpected extract event: {other:?}"),
    }
}


#[tokio::test]
async fn package_info_and_uninstall_lock_use_original_service_calls() {
    let h = Harness::new(
        vec![
            rule("pm list package -3", "package:com.a\r\npackage:com.b\r\n"),
            rule("getprop ro.build.version.sdk", "33\r\n"),
            rule("service call package 134", "Result: Parcel(00000001 '....')\r\n"),
            rule("service call package 133", "Result: Parcel(00000000 '....')\r\n"),
            rule(
                "findstr \"version\"",
                "    versionCode=10 minSdk=24 targetSdk=34\r\n    versionName=1.2.3\r\n",
            ),
            rule("primaryCpuAbi", "    primaryCpuAbi=arm64-v8a\r\n"),
        ],
        json!({}),
    );
    let adb = h.exe.display().to_string();
    let ev = run_job(Job::PackageInfo {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        pkg: "com.a".to_string(),
    })
    .await;
    match ev {
        Event::PackageInfo { result: Ok(info), .. } => {
            assert!(info.contains("versionName=1.2.3"));
            assert!(info.contains("arm64-v8a"));
        }
        other => panic!("unexpected package info event: {other:?}"),
    }

    let ev = run_job(Job::UninstallLockQuery {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        pkg: "com.a".to_string(),
    })
    .await;
    match ev {
        Event::UninstallLockQuery { result: Ok(info), .. } => {
            assert_eq!(info.num, 133);
            assert!(info.locked);
        }
        other => panic!("unexpected lock query event: {other:?}"),
    }

    let ev = run_job(Job::UninstallLockSet {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        pkg: "com.a".to_string(),
        num: 133,
        allow: false,
    })
    .await;
    match ev {
        Event::UninstallLockSet { result: Ok(msg), .. } => assert!(msg.contains("已禁止卸载 com.a")),
        other => panic!("unexpected lock set event: {other:?}"),
    }
    let ev = run_job(Job::UninstallLockSet {
        adb,
        serial: "FAKE123".to_string(),
        pkg: "com.a".to_string(),
        num: 133,
        allow: true,
    })
    .await;
    match ev {
        Event::UninstallLockSet { result: Ok(msg), .. } => assert!(msg.contains("已允许卸载 com.a")),
        other => panic!("unexpected lock set event: {other:?}"),
    }
    let log = h.log_text();
    assert!(log.contains("-s FAKE123 shell service call package 134 s16 com.a i32 0"), "{log}");
    assert!(log.contains("-s FAKE123 shell service call package 133  s16  com.a i32 1 i32 0"), "{log}");
    assert!(log.contains("-s FAKE123 shell service call package 133  s16  com.a i32 0 i32 0"), "{log}");
}


#[tokio::test]
async fn phone_screenshot_can_pull_to_screenshots_and_delete_remote() {
    let h = Harness::new(
        vec![
            rule("/system/bin/screencap", ""),
            rule("pull", "1 file pulled, 0 skipped.\r\n"),
            rule("rm /sdcard", ""),
        ],
        json!({}),
    );
    let dest_dir = h.path().join("Screenshots");
    let ev = run_job(Job::PhoneScreenshot {
        adb: h.exe.display().to_string(),
        serial: "FAKE123".to_string(),
        filename: "2026-12-31_04-15-00.png".to_string(),
        push_to_pc: true,
        delete_after: true,
        dest_dir: dest_dir.display().to_string(),
    })
    .await;
    match ev {
        Event::PhoneScreenshot { result: Ok(msg), .. } => {
            assert!(msg.contains("已推送"));
            assert!(msg.contains("Screenshots"));
        }
        other => panic!("unexpected phone screenshot event: {other:?}"),
    }
    assert!(dest_dir.is_dir());
    let log = h.log_text();
    assert!(log.contains("-s FAKE123 shell /system/bin/screencap -p /sdcard/2026-12-31_04-15-00.png"), "{log}");
    assert!(log.contains(&format!("-s FAKE123 pull /sdcard/2026-12-31_04-15-00.png {}", dest_dir.display())), "{log}");
    assert!(log.contains("-s FAKE123 shell rm /sdcard/2026-12-31_04-15-00.png"), "{log}");
}


#[tokio::test]
async fn smart_uninstall_routes_third_party_and_system_with_triple_warning_command() {
    let h = Harness::new(
        vec![
            rule("pm list package -3", "package:com.third\r\n"),
            rule("pm list package -s", "package:com.sys\r\n"),
            rule("uninstall com.third", "Success\r\n"),
            rule("pm uninstall -k --user 0 com.sys", "Success\r\n"),
        ],
        json!({}),
    );
    let adb = h.exe.display().to_string();
    let ev = run_job(Job::UninstallProbe {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        pkg: "com.third".to_string(),
    })
    .await;
    assert!(matches!(ev, Event::UninstallProbe { result: Ok(UninstallKind::ThirdParty), .. }));
    let ev = run_job(Job::UninstallProbe {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        pkg: "com.sys".to_string(),
    })
    .await;
    assert!(matches!(ev, Event::UninstallProbe { result: Ok(UninstallKind::System), .. }));
    let ev = run_job(Job::UninstallProbe {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        pkg: "com.missing".to_string(),
    })
    .await;
    assert!(matches!(ev, Event::UninstallProbe { result: Ok(UninstallKind::Missing), .. }));

    let ev = run_job(Job::SmartUninstall {
        adb: adb.clone(),
        serial: "FAKE123".to_string(),
        pkg: "com.third".to_string(),
        kind: UninstallKind::ThirdParty,
    })
    .await;
    match ev {
        Event::SmartUninstall { result: Ok(msg), .. } => assert!(msg.contains("已卸载 com.third")),
        other => panic!("unexpected third-party uninstall: {other:?}"),
    }
    let ev = run_job(Job::SmartUninstall {
        adb,
        serial: "FAKE123".to_string(),
        pkg: "com.sys".to_string(),
        kind: UninstallKind::System,
    })
    .await;
    match ev {
        Event::SmartUninstall { result: Ok(msg), .. } => assert!(msg.contains("已卸载系统软件 com.sys")),
        other => panic!("unexpected system uninstall: {other:?}"),
    }
    let log = h.log_text();
    assert!(log.lines().any(|l| l == "-s FAKE123 uninstall com.third"), "{log}");
    assert!(log.contains("-s FAKE123 shell pm uninstall -k --user 0 com.sys"), "{log}");
}


#[tokio::test]
async fn powerdumper_enable_checks_app_and_uses_original_start_command() {
    let h = Harness::new(
        vec![
            rule("pm path com.jamcz.powerdumper", "package:/data/app/powerdumper/base.apk\r\n"),
            rule("am force-stop com.jamcz.powerdumper", ""),
            rule("am start -n com.jamcz.powerdumper", "Starting: Intent { cmp=com.jamcz.powerdumper/.MainActivity }\r\n"),
        ],
        json!({}),
    );
    let ev = run_job(Job::PowerdumperEnable {
        adb: h.exe.display().to_string(),
        serial: "192.168.1.50:5555".to_string(),
    })
    .await;
    assert!(matches!(ev, Event::PowerdumperEnable { result: Ok(()), .. }));
    let log = h.log_text();
    assert!(log.contains("-s 192.168.1.50:5555 shell pm path com.jamcz.powerdumper"), "{log}");
    assert!(log.contains("-s 192.168.1.50:5555 shell am force-stop com.jamcz.powerdumper"), "{log}");
    assert!(log.lines().any(|l| l == "shell am start -n com.jamcz.powerdumper/.MainActivity"), "{log}");

    let missing = Harness::new(vec![], json!({}));
    let ev = run_job(Job::PowerdumperEnable {
        adb: missing.exe.display().to_string(),
        serial: "192.168.1.50:5555".to_string(),
    })
    .await;
    match ev {
        Event::PowerdumperEnable { result: Err(e), .. } => assert_eq!(e, "APP_MISSING"),
        other => panic!("unexpected powerdumper event: {other:?}"),
    }
}


#[tokio::test]
async fn app_metadata_job_pulls_apk_and_parses_application_label() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("apk-info-clean.apk");
    let h = Harness::new(
        vec![rule(
            "shell pm path com.example.app",
            "package:/data/app/com.example/base.apk\r\n",
        )],
        json!({
            "copy_to_last_from": fixture.display().to_string(),
            "stdout": "1 file pulled, 0 skipped.\r\n"
        }),
    );
    let ev = run_job(Job::AppMetadata {
        adb: h.exe.display().to_string(),
        serial: "FAKE123".to_string(),
        pkg: "com.example.app".to_string(),
        cache_dir: h.path().join("Cache").display().to_string(),
    })
    .await;
    match ev {
        Event::AppMetadata { result: Ok(meta), .. } => {
            assert_eq!(meta.label, "Tiny App for CTS");
        }
        other => panic!("unexpected app metadata event: {other:?}"),
    }
    let log = h.log_text();
    assert!(log.contains("-s FAKE123 pull /data/app/com.example/base.apk"), "{log}");
    let meta_dir = h.path().join("Cache").join("appmeta");
    assert!(!meta_dir.join("com.example.app.apk").exists(), "temporary APK should be removed");
}
