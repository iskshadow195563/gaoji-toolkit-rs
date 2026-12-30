#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod adb;
mod jobs;
mod model;
mod ui;

use adb::{detect_adb, AdbClient};
use ui::GaojiApp;

fn main() -> eframe::Result<()> {
    if std::env::args().any(|a| a == "--diagnose") {
        diagnose();
        return Ok(());
    }
    let options = eframe::NativeOptions {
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
                match client.packages(&serial, adb::PackageFilter::User).await {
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
