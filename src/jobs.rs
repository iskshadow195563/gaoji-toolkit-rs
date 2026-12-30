use crate::adb::{AdbClient, PackageFilter};
use crate::model::{Device, DeviceOverview, DisplayState};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Package,
    Display,
    Battery,
    Terminal,
}

#[derive(Clone, Debug)]
pub enum Job {
    Devices {
        adb: String,
    },
    Overview {
        adb: String,
        serial: String,
    },
    Display {
        adb: String,
        serial: String,
    },
    Packages {
        adb: String,
        serial: String,
        filter: PackageFilter,
    },
    Shell {
        adb: String,
        serial: String,
        cmd: String,
        kind: ActionKind,
        label: String,
    },
    Install {
        adb: String,
        serial: String,
        path: String,
    },
    ExtractApk {
        adb: String,
        serial: String,
        pkg: String,
        dest_dir: String,
    },
    Screenshot {
        adb: String,
        serial: String,
        dest: String,
    },
    Reboot {
        adb: String,
        serial: String,
        mode: String,
    },
}

#[derive(Debug)]
pub enum Event {
    Devices(Result<Vec<Device>, String>),
    Overview {
        serial: String,
        result: Result<DeviceOverview, String>,
    },
    Display {
        serial: String,
        result: Result<DisplayState, String>,
    },
    Packages {
        serial: String,
        filter: PackageFilter,
        result: Result<Vec<String>, String>,
    },
    Action {
        kind: ActionKind,
        label: String,
        result: Result<String, String>,
    },
    Install(Result<String, String>),
    ExtractApk {
        pkg: String,
        dest: String,
        result: Result<String, String>,
    },
    Screenshot {
        dest: String,
        result: Result<(u32, u32, Vec<u8>), String>,
    },
    Reboot(Result<String, String>),
}

pub async fn run_job(job: Job) -> Event {
    match job {
        Job::Devices { adb } => Event::Devices(AdbClient::new(adb).devices().await),
        Job::Overview { adb, serial } => {
            let result = AdbClient::new(adb).overview(&serial).await;
            Event::Overview { serial, result }
        }
        Job::Display { adb, serial } => {
            let result = AdbClient::new(adb).display_state(&serial).await;
            Event::Display { serial, result }
        }
        Job::Packages { adb, serial, filter } => {
            let result = AdbClient::new(adb).packages(&serial, filter).await;
            Event::Packages {
                serial,
                filter,
                result,
            }
        }
        Job::Shell {
            adb,
            serial,
            cmd,
            kind,
            label,
        } => {
            let result = AdbClient::new(adb).shell_action(&serial, &cmd).await;
            Event::Action {
                kind,
                label,
                result,
            }
        }
        Job::Install { adb, serial, path } => {
            Event::Install(AdbClient::new(adb).install_apk(&serial, &path).await)
        }
        Job::ExtractApk {
            adb,
            serial,
            pkg,
            dest_dir,
        } => {
            let dest = Path::new(&dest_dir)
                .join(format!("{pkg}.apk"))
                .display()
                .to_string();
            let result = AdbClient::new(adb).extract_apk(&serial, &pkg, &dest).await;
            Event::ExtractApk { pkg, dest, result }
        }
        Job::Screenshot { adb, serial, dest } => {
            let result = async {
                let bytes = AdbClient::new(adb).screenshot_png(&serial).await?;
                if let Some(parent) = Path::new(&dest).parent() {
                    if !parent.as_os_str().is_empty() {
                        std::fs::create_dir_all(parent).map_err(|e| format!("無法建立目錄：{e}"))?;
                    }
                }
                std::fs::write(&dest, &bytes).map_err(|e| format!("無法寫入檔案：{e}"))?;
                let img = image::load_from_memory(&bytes).map_err(|e| format!("PNG 解碼失敗：{e}"))?;
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                Ok((w, h, rgba.into_raw()))
            }
            .await;
            Event::Screenshot { dest, result }
        }
        Job::Reboot { adb, serial, mode } => {
            Event::Reboot(AdbClient::new(adb).reboot(&serial, &mode).await)
        }
    }
}
