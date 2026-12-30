#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use gaoji_toolkit::adb::{detect_adb, AdbClient, PackageFilter};
use gaoji_toolkit::jobs::{run_job, Event, Job};
use gaoji_toolkit::model::parse_battery;
use gaoji_toolkit::ui::GaojiApp;

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--diagnose") {
        diagnose();
        return Ok(());
    }
    if std::env::args().any(|a| a == "--selftest-device") {
        if !selftest_device() {
            std::process::exit(1);
        }
        return Ok(());
    }
    #[cfg(feature = "wgpu_renderer")]
    let renderer = eframe::Renderer::Wgpu;
    #[cfg(not(feature = "wgpu_renderer"))]
    let renderer = eframe::Renderer::Glow;
    let options = eframe::NativeOptions {
        renderer,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([900.0, 600.0])
            .with_app_id("gaoji-toolkit-rs"),
        ..Default::default()
    };
    eframe::run_native(
        "搞機工具箱 · Rust",
        options,
        Box::new(|cc| Ok(Box::new(GaojiApp::new(cc)))),
    )
}

fn diagnose() {
    let adb = detect_adb("");
    println!("detected adb: {:?}", adb);
    let Some(adb) = adb else {
        eprintln!("no adb.exe found");
        std::process::exit(2);
    };
    let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("tokio runtime error: {e}");
            std::process::exit(3);
        }
    };
    rt.block_on(async {
        let client = AdbClient::new(adb);
        match client.devices().await {
            Ok(devs) => {
                println!("devices: {} -> {:?}", devs.len(), devs);
                let Some(d) = devs.iter().find(|d| d.is_online()) else {
                    println!("no online device");
                    return;
                };
                let serial = d.serial.clone();
                let t = std::time::Instant::now();
                match client.overview(&serial).await {
                    Ok(ov) => println!(
                        "overview ({} ms): brand={} model={} android={} api={} size={} density={} battery={:?}",
                        t.elapsed().as_millis(),
                        ov.brand,
                        ov.model,
                        ov.android,
                        ov.sdk,
                        ov.wm_size,
                        ov.wm_density,
                        ov.battery
                    ),
                    Err(e) => println!("overview error: {e}"),
                }
                let t = std::time::Instant::now();
                match client.cpu_frequencies(&serial).await {
                    Ok(v) => println!("cpu frequencies ({} ms): {:?} MHz", t.elapsed().as_millis(), v),
                    Err(e) => println!("cpu frequencies error: {e}"),
                }
                let t = std::time::Instant::now();
                match client.packages(&serial, PackageFilter::User).await {
                    Ok(v) => println!(
                        "packages: {} in {} ms; first={:?}",
                        v.len(),
                        t.elapsed().as_millis(),
                        v.first()
                    ),
                    Err(e) => println!("packages error: {e}"),
                }
                let t = std::time::Instant::now();
                match client.display_state(&serial).await {
                    Ok(s) => println!("display ({} ms): {:?}", t.elapsed().as_millis(), s),
                    Err(e) => println!("display error: {e}"),
                }
                let t = std::time::Instant::now();
                match client.screenshot_png(&serial).await {
                    Ok(bytes) => println!(
                        "screenshot: {} bytes in {} ms, magic={:02x?}",
                        bytes.len(),
                        t.elapsed().as_millis(),
                        &bytes[..4.min(bytes.len())]
                    ),
                    Err(e) => println!("screenshot error: {e}"),
                }
            }
            Err(e) => println!("devices error: {e}"),
        }
    });
}

/// End-to-end self test against a real device. It performs only read calls and
/// *reversible* writes (battery simulation + reset; writing back the current
/// animation scale unchanged). Destructive package operations and reboot are
/// covered by the fake-adb integration tests instead of being run on a phone.
fn selftest_device() -> bool {
    let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("tokio runtime error: {e}");
            return false;
        }
    };
    rt.block_on(selftest_device_impl())
}

async fn selftest_device_impl() -> bool {
    let mut ok = true;
    macro_rules! check {
        ($cond:expr, $name:expr) => {
            if $cond {
                println!("PASS {}", $name);
            } else {
                println!("FAIL {}", $name);
                ok = false;
            }
        };
    }

    let Some(adb) = detect_adb("") else {
        println!("FAIL detect adb");
        return false;
    };
    let client = AdbClient::new(adb.clone());
    let devs = match client.devices().await {
        Ok(v) => v,
        Err(e) => {
            println!("FAIL devices: {e}");
            return false;
        }
    };
    let Some(dev) = devs.into_iter().find(|d| d.is_online()) else {
        println!("FAIL no online device");
        return false;
    };
    let serial = dev.serial;
    println!("device serial: {serial}");

    match client.overview(&serial).await {
        Ok(ov) => {
            check!(!ov.brand.is_empty() && !ov.model.is_empty(), "overview brand/model");
            check!(!ov.wm_size.is_empty(), "overview wm_size");
            println!("overview: {} {} Android {} API {}", ov.brand, ov.model, ov.android, ov.sdk);
        }
        Err(e) => {
            println!("FAIL overview: {e}");
            ok = false;
        }
    }

    match client.cpu_frequencies(&serial).await {
        Ok(freqs) => {
            println!("cpu frequencies MHz: {:?}", freqs);
            check!(!freqs.is_empty() && freqs.iter().all(|f| *f > 0), "cpu frequencies read");
            match client.cpu_frequency_table(&serial, 0).await {
                Ok(table) => {
                    println!("cpu0 available MHz: {:?}", table);
                    check!(!table.is_empty(), "cpu0 frequency table read");
                }
                Err(e) => {
                    println!("FAIL cpu0 frequency table: {e}");
                    ok = false;
                }
            }
        }
        Err(e) => {
            println!("FAIL cpu frequencies: {e}");
            ok = false;
        }
    }

    match client.packages(&serial, PackageFilter::User).await {
        Ok(v) => {
            println!("third-party packages: {}", v.len());
            check!(!v.is_empty(), "package list read");
        }
        Err(e) => {
            println!("FAIL packages: {e}");
            ok = false;
        }
    }

    match client.display_state(&serial).await {
        Ok(st) => {
            println!("display: {} {} {}", st.wm_size, st.wm_density, st.font_scale);
            check!(!st.wm_size.is_empty(), "display state read");
        }
        Err(e) => {
            println!("FAIL display: {e}");
            ok = false;
        }
    }

    // Use a directory next to the test executable (target/debug or
    // target/release). System temp dirs can be ACL-restricted for processes
    // launched from elevated shells on Windows.
    let scratch = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
        .join(format!("gaoji-toolkit-selftest-{}", std::process::id()));
    if let Err(e) = std::fs::create_dir_all(&scratch) {
        println!("FAIL create selftest scratch dir {}: {e}", scratch.display());
        return false;
    }

    // Screenshot through the same Job dispatcher the GUI uses, including PNG
    // decode into RGBA and on-disk file verification.
    let shot_dest = scratch.join("shot.png");
    let ev = run_job(Job::Screenshot {
        adb: adb.clone(),
        serial: serial.clone(),
        dest: shot_dest.display().to_string(),
    })
    .await;
    match ev {
        Event::Screenshot { serial: s, dest, result } => {
            check!(s == serial, "screenshot event serial");
            match result {
                Ok((w, h, rgba)) => {
                    let bytes = std::fs::read(&dest).unwrap_or_default();
                    check!(bytes.len() > 100 && bytes.starts_with(&[0x89, b'P', b'N', b'G']), "screenshot PNG file on disk");
                    check!(w > 0 && h > 0 && rgba.len() == (w * h * 4) as usize, "screenshot decoded to RGBA");
                    println!("screenshot: {w}x{h}, {} bytes -> {dest}", bytes.len());
                }
                Err(e) => {
                    println!("FAIL screenshot job: {e}");
                    ok = false;
                }
            }
            let _ = std::fs::remove_file(&dest);
        }
        other => {
            println!("FAIL screenshot unexpected event: {other:?}");
            ok = false;
        }
    }

    // Pull a small system APK to disk through the same Job dispatcher.
    let extract_root = scratch.join("apk");
    let pkg = "com.android.shell";
    let ev = run_job(Job::ExtractApk {
        adb: adb.clone(),
        serial: serial.clone(),
        pkg: pkg.to_string(),
        dest_dir: extract_root.display().to_string(),
    })
    .await;
    match ev {
        Event::ExtractApk { dest, result, .. } => match result {
            Ok(msg) => {
                let meta = std::fs::metadata(&dest);
                let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                check!(size > 0, "extract_apk writes a non-empty file");
                println!("extract_apk: {msg} -> {dest} ({size} bytes)");
                let _ = std::fs::remove_file(&dest);
            }
            Err(e) => {
                println!("FAIL extract_apk: {e}");
                ok = false;
            }
        },
        other => {
            println!("FAIL extract_apk unexpected event: {other:?}");
            ok = false;
        }
    }
    let _ = std::fs::remove_dir_all(&extract_root);

    let metadata_cache = scratch.join("metadata-cache");
    let ev = run_job(Job::AppMetadata {
        adb: adb.clone(),
        serial: serial.clone(),
        pkg: pkg.to_string(),
        cache_dir: metadata_cache.display().to_string(),
    })
    .await;
    match ev {
        Event::AppMetadata { result, .. } => match result {
            Ok(meta) => {
                check!(!meta.label.trim().is_empty(), "app metadata resolves application label");
                println!(
                    "app metadata: label={} icon_bytes={}",
                    meta.label,
                    meta.icon_png.as_ref().map(|b| b.len()).unwrap_or(0)
                );
            }
            Err(e) => {
                println!("FAIL app metadata: {e}");
                ok = false;
            }
        },
        other => {
            println!("FAIL app metadata unexpected event: {other:?}");
            ok = false;
        }
    }
    let _ = std::fs::remove_dir_all(&metadata_cache);

    // Reversible battery write: set a fake level, read it back, then ALWAYS reset.
    let original_level = client
        .shell(&serial, "dumpsys battery", 20)
        .await
        .ok()
        .and_then(|t| parse_battery(&t).level);
    let target_level = if original_level == Some(42) { 37 } else { 42 };
    match client
        .shell_action(&serial, &format!("dumpsys battery set level {target_level}"))
        .await
    {
        Ok(out) => {
            let read = client
                .shell(&serial, "dumpsys battery", 20)
                .await
                .ok()
                .and_then(|t| parse_battery(&t).level);
            check!(read == Some(target_level), "battery set level applied and read back");
            println!("battery set level {target_level}: out={out:?} readback={read:?}");
        }
        Err(e) => {
            println!("FAIL battery set level: {e}");
            ok = false;
        }
    }
    match client.shell_action(&serial, "dumpsys battery reset").await {
        Ok(out) => {
            let read = client
                .shell(&serial, "dumpsys battery", 20)
                .await
                .ok()
                .and_then(|t| parse_battery(&t).level);
            let restored = read != Some(target_level) || original_level == Some(target_level);
            check!(restored, "battery reset restores real level");
            println!("battery reset: out={out:?} readback={read:?} original={original_level:?}");
        }
        Err(e) => {
            println!("FAIL battery reset: {e}");
            ok = false;
        }
    }

    // Idempotent settings write: write back the current animation scale (no visual change).
    let current = client
        .shell(&serial, "settings get global window_animation_scale", 15)
        .await
        .unwrap_or_default();
    let current = current.trim().to_string();
    if !current.is_empty() && current != "null" {
        match client
            .shell_action(
                &serial,
                &format!("settings put global window_animation_scale {current}"),
            )
            .await
        {
            Ok(_) => {
                let read = client
                    .shell(&serial, "settings get global window_animation_scale", 15)
                    .await
                    .unwrap_or_default();
                check!(read.trim() == current, "settings put animation scale (idempotent) read back");
                println!("window_animation_scale kept at {current}");
            }
            Err(e) => {
                println!("FAIL animation scale write: {e}");
                ok = false;
            }
        }
    } else {
        println!("SKIP animation scale write (current value unavailable)");
    }

    let _ = std::fs::remove_dir_all(&scratch);
    println!("NOTE destructive package writes and reboot are verified with fake-adb integration tests, not on this phone.");
    println!("SELFTEST_DEVICE: {}", if ok { "PASS" } else { "FAIL" });
    ok
}
