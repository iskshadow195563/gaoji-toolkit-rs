//! Local wall-clock formatting used by original-file compatibility features.

#[cfg(windows)]
fn local_parts() -> (u16, u16, u16, u16, u16, u16) {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTime);
    }
    let mut st = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    (st.year, st.month, st.day, st.hour, st.minute, st.second)
}

/// Mirrors `Conversions.ToString(DateAndTime.Now)` under a zh-CN locale,
/// e.g. `2026/12/31 4:15:00`.
pub fn now_datetime() -> String {
    #[cfg(windows)]
    {
        let (y, mo, d, h, mi, s) = local_parts();
        format!("{y}/{mo}/{d} {h}:{mi:02}:{s:02}")
    }
    #[cfg(not(windows))]
    {
        String::new()
    }
}

/// Mirrors `DateAndTime.Now.ToString("yyyy-MM-dd_HH:mm:ss")` used by
/// `runCmd.WriteLog` for `Log\history.txt`.
pub fn history_timestamp() -> String {
    #[cfg(windows)]
    {
        let (y, mo, d, h, mi, s) = local_parts();
        format!("{y:04}-{mo:02}-{d:02}_{h:02}:{mi:02}:{s:02}")
    }
    #[cfg(not(windows))]
    {
        String::new()
    }
}

/// `DateTime.Now.ToString("yyyy-MM-dd_HH-mm-ss")` used by the phone screenshot
/// button.
pub fn screenshot_timestamp() -> String {
    #[cfg(windows)]
    {
        let (y, mo, d, h, mi, s) = local_parts();
        format!("{y:04}-{mo:02}-{d:02}_{h:02}-{mi:02}-{s:02}")
    }
    #[cfg(not(windows))]
    {
        String::new()
    }
}
