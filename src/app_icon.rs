//! Resolve a renderable icon from an APK.
//!
//! `apk-info` returns the manifest's `android:icon`. Modern apps often point
//! this at an adaptive-icon XML (`mipmap-anydpi-v26/ic_launcher.xml`), which
//! is not itself an image. In that case we select the highest-density legacy
//! `mipmap` PNG/WebP launcher icon bundled in the same APK.

use apk_info::Apk;

fn icon_score(path: &str) -> i32 {
    let lower = path.to_ascii_lowercase();
    if !(lower.ends_with(".png") || lower.ends_with(".webp")) || !lower.starts_with("res/") {
        return -1;
    }
    let file = lower.rsplit('/').next().unwrap_or("");
    if file.contains("foreground")
        || file.contains("background")
        || file.contains("monochrome")
        || file.contains("adaptive")
    {
        return -1;
    }
    let mut score = 0;
    if lower.contains("mipmap") {
        score += 100;
    } else if lower.contains("drawable") {
        score += 40;
    } else {
        return -1;
    }
    if file.starts_with("ic_launcher") {
        score += 80;
    } else if file.contains("launcher") {
        score += 55;
    } else if file.contains("app_icon") || file.contains("icon") {
        score += 25;
    } else {
        return -1;
    }
    for (density, points) in [
        ("xxxhdpi", 50),
        ("xxhdpi", 45),
        ("xhdpi", 40),
        ("hdpi", 35),
        ("mdpi", 30),
        ("ldpi", 20),
    ] {
        if lower.contains(density) {
            score += points;
            break;
        }
    }
    if file.contains("round") {
        score += 2;
    }
    score
}

pub fn pick_legacy_icon<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    names
        .into_iter()
        .filter_map(|path| {
            let score = icon_score(path);
            (score > 0).then_some((score, path))
        })
        .max_by_key(|(score, _)| *score)
        .map(|(_, path)| path)
}

pub fn icon_bytes_from_apk(apk: &Apk) -> Option<Vec<u8>> {
    if let Some(icon) = apk.get_application_icon() {
        let lower = icon.to_ascii_lowercase();
        if lower.ends_with(".png") || lower.ends_with(".webp") {
            if let Ok((bytes, _)) = apk.read(&icon) {
                if !bytes.is_empty() {
                    return Some(bytes);
                }
            }
        }
    }
    let names: Vec<&str> = apk.namelist().collect();
    let chosen = pick_legacy_icon(names)?;
    apk.read(chosen)
        .ok()
        .map(|(bytes, _)| bytes)
        .filter(|bytes| !bytes.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_icon_falls_back_to_best_legacy_mipmap() {
        let names = [
            "res/mipmap-anydpi-v26/ic_launcher.xml",
            "res/mipmap-anydpi-v26/ic_launcher_foreground.xml",
            "res/mipmap-mdpi-v4/ic_launcher.png",
            "res/mipmap-xxxhdpi-v4/ic_launcher.png",
            "res/mipmap-xxxhdpi-v4/ic_launcher_foreground.png",
            "res/drawable/icon.png",
            "classes.dex",
        ];
        assert_eq!(
            pick_legacy_icon(names),
            Some("res/mipmap-xxxhdpi-v4/ic_launcher.png")
        );
    }

    #[test]
    fn no_legacy_image_returns_none_and_drawable_is_lower_priority() {
        assert_eq!(
            pick_legacy_icon([
                "res/mipmap-anydpi-v26/ic_launcher.xml",
                "res/mipmap-xxxhdpi-v4/ic_launcher_foreground.webp",
            ]),
            None
        );
        assert_eq!(
            pick_legacy_icon(["res/drawable/app_icon.webp", "res/mipmap-mdpi/ic_launcher.png"]),
            Some("res/mipmap-mdpi/ic_launcher.png")
        );
        assert_eq!(
            pick_legacy_icon(["res/drawable-xxhdpi/app_icon.webp", "classes.dex"]),
            Some("res/drawable-xxhdpi/app_icon.webp")
        );
    }
}
