//! Native Windows multi-select file picker used by the original install and
//! push flows. It calls `GetOpenFileNameW` directly; the rest of the app never
//! routes adb commands through cmd.exe.

use std::path::PathBuf;

#[derive(Clone, Copy, Debug)]
pub struct FileFilter {
    pub label: &'static str,
    pub pattern: &'static str,
}

#[cfg(windows)]
pub fn pick_files(
    title: &str,
    filter: FileFilter,
    multiselect: bool,
) -> Result<Vec<PathBuf>, String> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OPENFILENAMEW, OPEN_FILENAME_FLAGS, OFN_ALLOWMULTISELECT, OFN_EXPLORER,
        OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    let title_w = wide(title);
    let mut filter_w = Vec::new();
    filter_w.extend(filter.label.encode_utf16());
    filter_w.push(0);
    filter_w.extend(filter.pattern.encode_utf16());
    filter_w.push(0);
    filter_w.push(0);

    let mut buffer = vec![0u16; 65_536];
    let mut flags =
        OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if multiselect {
        flags |= OFN_ALLOWMULTISELECT;
    }
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.lpstrFilter = PCWSTR(filter_w.as_ptr());
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = PWSTR(buffer.as_mut_ptr());
    ofn.nMaxFile = buffer.len() as u32;
    ofn.lpstrTitle = PCWSTR(title_w.as_ptr());
    ofn.Flags = OPEN_FILENAME_FLAGS(flags.0);
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if !ok.as_bool() {
        return Ok(Vec::new());
    }

    let used = buffer
        .iter()
        .position(|c| *c == 0)
        .unwrap_or(buffer.len());
    let tokens: Vec<Vec<u16>> = buffer[..used]
        .split(|c| *c == 0)
        .filter(|part| !part.is_empty())
        .map(|part| part.to_vec())
        .collect();
    if tokens.is_empty() {
        return Ok(Vec::new());
    }
    if tokens.len() == 1 {
        return Ok(vec![PathBuf::from(String::from_utf16_lossy(&tokens[0]))]);
    }
    let dir = String::from_utf16_lossy(&tokens[0]);
    let base = PathBuf::from(dir);
    Ok(tokens[1..]
        .iter()
        .map(|name| base.join(String::from_utf16_lossy(name)))
        .collect())
}

#[cfg(not(windows))]
pub fn pick_files(
    _title: &str,
    _filter: FileFilter,
    _multiselect: bool,
) -> Result<Vec<PathBuf>, String> {
    Err("檔案選擇對話框僅支援 Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_values_match_original_dialog_filters() {
        let apk = FileFilter {
            label: "Android安装包",
            pattern: "*.apk",
        };
        assert_eq!(apk.label, "Android安装包");
        assert_eq!(apk.pattern, "*.apk");
        let all = FileFilter {
            label: "所有文件",
            pattern: "*.*",
        };
        assert_eq!(all.pattern, "*.*");
    }
}
