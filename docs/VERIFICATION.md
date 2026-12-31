# v0.4.1 驗證紀錄

日期：2026-12-31（功能驗證）、2027-01-01（MITNC-1.1 授權變更）
環境：Windows 11（x64）、Rust 1.98、Redmi Note 10 Pro（Android 13）USB、SDK adb 37.0.3。

## 1. 自動化測試（本機）

```powershell
cargo test --locked
```

結果：**40 個單元測試 + 25 個假 adb 整合測試 + 1 個 APK fixture 整合測試全部通過（66 passed, 0 failed）**。

- 單元測試：`adb.rs` 命令建構確認不經 `cmd.exe`、CPU 頻率 kHz→MHz 換算、明確不存在的自訂 adb 路徑被拒絕、套件名稱驗證；`model.rs` 裝置／getprop／電池（忽略 Max charging voltage）／wm override／套件解析、螢幕逾時 `2147483647 ms` →「永不（系統最大值）」、未知逾時 `None`、`trim_output_tail` 多位元組中文截尾保持合法 UTF-8；`jobs.rs` 的 `RequestTracker` 世代過濾（只接受每主題最新請求、切換裝置時丟棄所有裝置主題、adb 失效時全部失效）；`ui.rs` 的 `RetryLatch`／`auto_load_needed` 失敗鎖定（手動重試或重新進入分頁才解除）與在線裝置判斷（offline／unauthorized／不存在 → 不可操作）。
- 假 adb 整合測試（`tests/adb_integration.rs`，使用 `src/bin/fake-adb.rs`）：
  - `reads_use_direct_adb_and_parse_overview`：確認 `devices -l`、`-s FAKE123 shell getprop/wm size/wm density/dumpsys battery`、`scaling_cur_freq` 的精確參數，且日誌沒有 `cmd.exe`／`/c`。
  - `cpu_frequency_table_job_reports_core_and_serial`：`CpuTable` 任務傳遞 core 與 serial，命令為 `cpu2/cpufreq/scaling_available_frequencies`。
  - `package_display_and_battery_writes_pass_exact_arguments`：逐條驗證停用／啟用／清除資料／卸載（使用者／完全）／強制停止／啟動／wm size／wm density／settings put／dumpsys battery set/reset 的精確 adb 參數。
  - `failed_write_propagates_stderr_and_nonzero_exit`：非零退出與 `DELETE_FAILED_DEVICE_POLICY_MANAGER` 錯誤原文回傳為 `Err`。
  - `install_and_extract_apk_use_expected_arguments`：`install -r`、`pm path`、`pull` 的參數與成功事件。
  - `failed_install_is_reported_and_bad_package_is_rejected_before_pm_path`：安裝失敗原文回傳；`../evil` 被拒且不會執行 `pm path`。
  - `screenshot_job_writes_png_and_decodes_rgba`：假 adb 串流 2×3 PNG → `Job::Screenshot` 寫檔、解碼成 RGBA、事件帶 serial。
  - `reboot_job_passes_mode_and_serial`：`-s FAKE123 reboot recovery` 與 `-s FAKE123 reboot`。
  - `script_job_runs_lines_in_order_and_stops_on_first_error`：多行腳本依序執行、略過 `#` 註解、遇錯停止且不執行後續指令、完整記錄每個指令與錯誤。
  - `display_state_preserves_never_timeout_ms`：`settings get system screen_off_timeout` = 2147483647 時回傳值不被截斷／改寫。
  - `display_state_marks_unparseable_timeout_as_unknown_not_zero`：`null`／非數字 → `None`，不是 0。
  - `package_display_and_battery_writes_pass_exact_arguments` 另含 `input keyevent 3`、`input tap 540 1200`、`input swipe 540 1800 540 600 300` 的參數驗證。
  - `timeout_kills_child_and_never_reaches_marker`：子程序延遲 1500 ms；1 秒逾時後回傳 `Err("逾時")`；等待 900 ms 後 marker 不存在（子程序被 kill_on_drop 終止）。
  - `missing_fake_adb_binary_is_an_error_not_silence`。

## 2. 真機端到端自測

```powershell
cargo run --bin gaoji-toolkit -- --selftest-device
```

實際輸出摘要（完整輸出見本機 `target/evidence/selftest-device.txt`，該目錄被 gitignore）：

```
overview: Redmi Redmi Note 10 Pro Android 13 API 33
PASS overview brand/model
PASS overview wm_size
cpu frequencies MHz: [500, 500, 500, 500, 437, 437, 437, 659]
PASS cpu frequencies read
cpu0 available MHz: [2000, 1800, 1725, 1625, 1525, 1450, 1350, 1250, 1075, 1000, 925, 850, 750, 675, 600, 500]
PASS cpu0 frequency table read
third-party packages: 49
PASS package list read
display: 1080x2400 440 1
PASS display state read
PASS screenshot event serial
PASS screenshot PNG file on disk
PASS screenshot decoded to RGBA
screenshot: 1080x2400, 247217 bytes
PASS extract_apk writes a non-empty file
extract_apk: ... com.android.shell.apk ... (176809 bytes)
PASS battery set level applied and read back
battery set level 42: out="" readback=Some(42)
PASS battery reset restores real level
battery reset: out="" readback=Some(65) original=Some(65)
PASS settings put animation scale (idempotent) read back
window_animation_scale kept at 1.0
SELFTEST_DEVICE: PASS
```

限制：`--selftest-device` 不會在真機執行停用、卸載、清除資料、安裝 APK 或重啟（避免破壞使用者手機資料）；這些以第 1 節的假 adb 整合測試驗證精確參數、成功與失敗輸出。真機只做唯讀 + 可還原寫入（電池模擬後 `dumpsys battery reset` 還原實際電量；動畫縮放寫回原值 1.0）。

## 3. GUI 冒煙測試

- `scripts/gui_smoke.py`：release exe 啟動，首個可見視窗 **0.26 s**，PrintWindow 截圖成功。
- 在 release GUI 實際點擊「讀取 CPU 頻率」按鈕後顯示 8 個核心：`CPU0: 1250 MHz … CPU7: 2032 MHz`（截圖存於本機 `target/gui_smoke_cpu.png`，未提交以免帶入裝置序號）。
- CPU 頻率表（core0）由 `--selftest-device` 真機讀取驗證。
- 在 release GUI 實際點擊「截圖」分頁 →「擷取螢幕」：`target/release/screenshots/screenshot.png` 產生，視窗內顯示 1080×2400 的手機畫面預覽；狀態列顯示「截圖已儲存」與完整路徑；證明 GUI 的截圖預覽路徑端到端可用。
- 螢幕逾時修正：release GUI 的「顯示與系統」頁在真機（目前值 2147483647 ms）顯示「目前 永不（系統最大值）」、輸入框為 `2147483647` 毫秒並有「設為永不」按鈕，不再被 clamp 成 1800 秒；按下套用時會以目前輸入值 2147483647 產生 `settings put system screen_off_timeout 2147483647`（與目前值相同，不改變行為）。
- 腳本分頁：release GUI 實際按「執行腳本」，真機輸出顯示 `$ getprop ro.product.model` → `M2104K10AC`、`$ wm size` → `Physical size: 1080x2400`，狀態列顯示「腳本執行完成」。
- 狀態列修正：觸發截圖儲存後，長路徑訊息在獨立第一行完整顯示，第二行左側 adb 路徑、右側「背景工作 0」，不再被覆蓋或重疊。
- **v0.3.1 失敗鎖定實測**：用假 adb（settings get 回傳 error: permission denied）啟動 release GUI，點入「顯示與系統」：0.6 秒後日誌有 8 行（devices + overview 4 條 + display 3 條，其中 settings get 1 次），之後每 0.6 秒取樣到 4.8 秒仍維持 8 行／settings get 1 次，證明失敗後沒有自動重試迴圈；GUI 顯示「尚未成功讀取顯示設定；為避免誤寫，套用表單已停用。請按『重新讀取』取得目前值。」且整個套用表單未出現。
- **v0.3.1 顯示未知逾時**：真機/假 adb 測試 `null` 與 `not-a-number` 都回傳 `None`，不是 0；真機 2147483647 仍為「永不（系統最大值）」。
- **v0.3.1 多字節輸出截尾**：單元測試以 `"中".repeat(70_000)`（210,000 bytes）截到 100,001 bytes，結果 99,999 bytes 且全部字元合法（不會 panic）。
- **v0.4.0 新增**：SystemUi 解析與圖示黑名單 roundtrip、電池取樣（含功率）、安裝降級 `-r -d`、主機 `adb` 命令參數、腳本執行與輸入模擬整合測試；release GUI 已實際打開「系統介面」分頁載入真機設定（截圖 `target/gui_systemui.png`）。
- **v0.4.0 控機腳本（.bat 工作流）**：
  - 9 個 `script_gen` 單元測試逐字驗證原版模板與片段：新建腳本模板、6 個 keySimu 片段（含 `keyevent 3 ` 尾隨空格、164 靜音、手機端 `screencap -p /sdcard/screen.png`）、runCtl 自訂延時與 `If %n%==6 goto  nn` 迴圈、4 個軟體控制片段、5 個系統控制片段（Recovery/Fastboot 無 `-s`、`adb reboot fastboot`）、觸控點擊／長按／滑動、指針座標兩空格命令、AutoDelay 固定區塊；另驗證選區取代／游標插入與多位元組字元索引、CRLF 正規化、ScriptStore 清單／讀寫／UTF-8 無 BOM／拒絕路徑穿越／拒絕覆寫、以及實際呼叫 Windows `cmd.exe` 執行含空格與中文檔名的 `.bat`。
  - 假 adb release GUI 端到端（`target/script_gui_test.py`，本機產物不提交）：載入 `demo.bat` → 勾選「自动延时」→ 按鍵模擬「主页」→ 編輯區末尾出現 `adb -s FAKE123 shell input keyevent 3 `／`echo 模拟主页键` ＋ `choice /t 1 /d y /n >nul ` 區塊 → 按「保存并运行」→ 檔案以 CRLF 寫回、狀態列顯示「已启动」、`.bat` 內 `echo run_ok>"...marker.txt"` 實際產生 marker。另一個 `select.bat` 先按 Ctrl+A 全選再插入「返回」片段，寫回檔案**只剩** `adb -s FAKE123 shell input keyevent 4 `／`echo 返回键`，證明 GUI 使用取代選區而非固定附加檔尾。截圖：`target/gui_script_inserted.png`、`target/gui_script_saved.png`、`target/gui_script_replaced.png`。
  - **v0.4.0 應用管理／首頁／無級調節（本機自動化與單元／整合證據）**：
    - Google 18 套件（框架／服務／備份／播客／One／Pay／Youtube／Chrome／鍵盤／商店／音樂／電影／雲盤／Duo／地圖／相簿／搜尋／郵箱）逐項 `pm enable`／`pm disable-user`，無確認、不寫操作歷史；假 adb 驗證命令順序與不帶 `--user 0`。
    - 前景套件：原版 `dumpsys window | findstr mCurrentFocus` 解析器測試（正常與 `mCurrentFocus=null`）；UI 只在 Apps 分頁且裝置在線時每秒提交一次，假 adb 日誌已觀察到重複輪詢；離開分頁後 `tick_foreground` 直接停止排程（程式碼路徑）。
    - 多檔安裝：`install <apk>`（關閉降級）、`install --bypass-low-target-sdk-block -r -d <apk>`（開啟降級＋SDK>33），以假 adb 驗證精確 argv、成功／失敗計數、`Log\file.txt` 內容；多檔推送驗證 `<push_path><filename>` 拼接與「stdout 含 pushed」判定。
    - 操作歷史：`\r\nYYYY-MM-DD_HH:mm:ss     <op>     <pkg>` 逐字元測試、UTF-8 無 BOM、追加；「操作记录」不存在檔案時顯示「没有任何操作记录！」。
    - 提取 APK 以 `versionName=` 命名 `ApkExt\<pkg>_<version>.apk`；`versionName` 缺失時回退 `<pkg>.apk`（整合測試）。
    - 軟體資訊 `dumpsys package ... | findstr version/primaryCpuAbi`；卸載鎖 SDK 25–35 transaction code 對照表與 `service call package` 雙空格命令，含查詢→確認→設定→再查流程（整合測試）。
    - 首頁無線 ADB 命令序列：`ip addr ... | findstr inet` → `adb tcpip 5555` → `adb connect <ip>`；斷開 `adb -s <serial> disconnect <serial>`（整合測試）。
    - 無級調節純函式：滑桿 0..100 × 0.04 換算（0／0.04／1／1.2／3／4x）與逾時秒數格式（60000ms→60、2147483647→2147483.647）單元測試；UI 指令為 `settings put system font_scale`、`settings put global window_animation_scale|transition_animation_scale|animator_duration_scale`，鎖屏套用 `screen_off_timeout = 秒 × 1000` 且保留確認。
    - 顯示控制：`dp_to_dpi(1080,360)=480`、`dpi_to_dp(1080,440)=393`、`display_width_from_size("1080x2400")=1080` 單元測試；`wm density <round(width*160/dp)>`；手機截屏整合測試驗證 `/system/bin/screencap -p /sdcard/<time>.png`、`pull` 到 `Screenshots` 目錄、`rm /sdcard/<time>.png`，事件回傳「已推送 … 到Screenshots目录」。
    - 設定／關於：五組原版 Material 主題色表（BlueGrey800、Teal700、Indigo500、RGB(64,78,231)、RGB(166,152,1) 與各自 accent／CPU 文字色）單元測試；首次切換主題由 1 開始、5 後回 1；預設啟動頁只列原版 8 個頁面（主页、软件管理、显示设置、系统界面、电池管理、无级调节、控机脚本、ADB终端）；關於頁加入版本資訊、免責／永久免費／版權文案與七個作者連結。
    - 系統介面：Android SDK>28 且 `show_android10` 為真時首次進入顯示原版警告並持久化關閉；去除 WiFi x/! 成功後以原版對話框提示手動切飛航模式驗證。
    - 智能卸載：假 adb 驗證 `pm list package -3`／`-s` 分流（第三方／系統／不存在）；第三方實際 argv 為 `-s FAKE123 uninstall com.third`，系統為 `-s FAKE123 shell pm uninstall -k --user 0 com.sys`；UI 第三階段警告按鈕文案與原版一致（「坚持卸载」→「我是老手，已备份数据且有丰富的玩机救砖经验」→「同意，一切后果由我个人承担」）。
    - 分頁結構：單元測試鎖定 `TABS` 為原版 10 頁順序（設備概覽→應用管理→顯示與系統→系統介面→電池→無級調節→控机脚本→ADB 終端→設定→關於）；`START_TABS` 八個原版選項全部落在前 8 頁。Rust 額外 `exec-out` 截圖預覽改為顯示控制內的獨立視窗。
    - 首頁硬體資訊：假 adb 驗證 ODM `husky_odm`、主板 ID `0xABC123`、內核 `5.15.104-android14`、`/proc/uptime` 90061.20 秒 → 1天1時1分、`/dev/block` 含 `sda` → UFS；單元測試 `parse_uptime_seconds`、`format_uptime`、`flash_type_from_blocks`。
    - 電池功率計：假 adb 驗證 `pm path com.jamcz.powerdumper`、`-s <wifi-serial> shell am force-stop`，以及原版無 `-s` 的 `shell am start -n com.jamcz.powerdumper/.MainActivity`；App 不存在回傳 `APP_MISSING`，UI 恢復未勾選並顯示「App未安装／请先安装《功率计》App」；非無線 serial 直接拒絕並提示切換無線偵錯。
    - 一次性提示：`is_xiaomi_brand` 覆蓋 Redmi／Xiaomi／BlackShark 與非小米品牌單元測試；首次讀到裝置資訊時顯示 MIUI/HyperOS USB 安全設定提醒並持久化 `miSafeDebug`；啟動 10 秒計時（只請求必要重繪）顯示永久免費提示，按鈕開啟 `https://www.jamcz.com` 與 `https://space.bilibili.com/251013709`，寫入 `showAlwaysFreeDiag=false`。
    - 應用名稱／圖示：`tests/apk_metadata.rs` 以 `apk-info` crate 的 Apache-2.0 `clean.apk` fixture 解析出 `application label = "Tiny App for CTS"`；假 adb 測試 `Job::AppMetadata` 透過 `pm path` + `pull` 複製 fixture 到快取、解析 label、刪除暫存 APK；adaptive icon fallback 單元測試覆蓋最高密度 legacy mipmap 選擇與 foreground/background 排除；真機 `--selftest-device` 對 `com.android.shell` 成功輸出 `app metadata: label=Shell icon_bytes=138`（由 adaptive XML fallback 取得 legacy PNG）。
    - 設定預設：`settings_defaults_match_original_application_settings` 鎖定 `autoFill=true`、`showAndroid10=true`、`showAlwaysFreeDiag=true`、`miSafeDebug=false`、`assHelp=false`、PushToPc 系列 false、`pushFilePath=/sdcard/`、`DThemeNum=3`、`StartPageIndex=0`。
  - **GUI 白窗與 wgpu 驗證（v0.4.0）**：2026-12-31 04:40 後本機預設 glow renderer 的所有 eframe GUI（含未修改、先前已驗證的 v0.3.1 binary）皆白窗；程式 update、adb 前景輪詢正常且無 panic，DWM 正常。已加入可選 `--features wgpu_renderer`（`eframe/wgpu`，不影響預設 glow 建置），以 `target/wgpu-target/release/gaoji-toolkit.exe` 實測七個原版分頁 release GUI 全部正常渲染並截圖：
    - `target/gui_overview_wgpu.png`：首頁 ODM、主板 ID、內核、閃存 UFS、已開機 1天1時1分。
    - `target/gui_apps_meta_wgpu.png`：Apps 頁、自動填充開啟、前景套件、Google 18 選項；假 adb pull fixture 後，選取項顯示解析 label「Tiny App for CTS」並寫回清單顯示「名稱 · 套件」。
    - `target/gui_display_wgpu.png`：顯示控制、DPI/dp 密度、最小寬度 dp、原版按鍵列、進階截圖預覽。
    - `target/gui_nolevel_wgpu.png`：無級調節三組動畫＋字體滑桿、鎖屏 60 秒。
    - `target/gui_scripts_wgpu.png`：原版控机腳本分頁（demo.bat 清單）。
    - `target/gui_settings_wgpu.png`：主題 3/5、8 個預設啟動頁、推送/截屏/終端設定。
    - `target/gui_about_wgpu.png`：原版版本資訊、免責／永久免費／版權、七個作者連結。
    - 以上截圖均為本機 `target/` 產物（未提交進 git），用於視覺驗證；預設 glow 路徑的程式碼未變更。

## 4. 乾淨 checkout 的 CI 等效驗證

本機從 GitHub 遠端重新 clone 到獨立目錄後執行與 workflow 完全相同的命令：

```powershell
git clone https://github.com/iskshadow195563/gaoji-toolkit-rs.git clean-copy
cd clean-copy
cargo test --locked
cargo build --release --locked
```

在 GitHub 遠端 `main` 的乾淨 clone（v0.4.0，commit `82de608`）上實際執行：`cargo test --locked` → 40 個單元測試 + 25 個假 adb 整合測試 + 1 個 APK fixture 測試全部通過（66 passed, 0 failed）；`cargo build --release --locked` → Finished release，產物 `target/release/gaoji-toolkit.exe` 4,699,136 bytes。完整紀錄見本機 `target/evidence/clean-v040.txt`。

### v0.4.1 Release（MITNC-1.1）

- Release 頁：https://github.com/iskshadow195563/gaoji-toolkit-rs/releases/tag/v0.4.1
- 授權變更：專案由 MIT 改為 **MIT + No Capture License (MITNC-1.1)**，SPDX `LicenseRef-MITNC-1.1`；`LICENSE` 為官方完整條文，著作權人為 `iskshadow195563`。
- `NC` 指 **No Capture**，不是 Non-Commercial；官方將此授權標示為 Source-Available License（非 OSI Open Source）。官方倉庫：https://github.com/the-shop/mitnc
- `Cargo.toml` 套件版本 `0.4.1`，license 欄位 `LicenseRef-MITNC-1.1`；預設 glow 與 wgpu 執行檔皆已重建。
- 功能與 v0.4.0 相同；66 項測試全部通過。

### v0.4.0 Release

- Release 頁：https://github.com/iskshadow195563/gaoji-toolkit-rs/releases/tag/v0.4.0
- 產物：`gaoji-toolkit-v0.4.0-windows-x64.zip`（5,738,168 bytes；SHA-256 `0a1404bfb72a618de40a6440b1f627ca0d521b382deb6328b53b005370058284`）
- 內含預設 glow `gaoji-toolkit.exe` 與可選 wgpu `gaoji-toolkit-wgpu.exe`，及 README／LICENSE／VERIFICATION。

## 5. GitHub Actions 排程狀況（2026-12-31）

- 倉庫 Actions 已啟用（`gh api repos/.../actions/permissions` → `{"enabled":true,"allowed_actions":"all"}`）；workflow `build` 狀態 active。
- 觸發紀錄：
  - 2026-12-30T19:06:52Z `main` push（windows-latest）run 52819862917；tag v0.1.0 run 52819884204。兩者停在 queued **16 分鐘**，無 job steps，之後手動取消。
  - 改為 `windows-2022`、加入 `workflow_dispatch` 後：2026-12-30T19:27:53Z push run 52823497206、19:28:01Z workflow_dispatch run 52823518748，狀態仍為 queued、runner_name=null、steps=0。
  - v0.3.0 推送後 run 52828795462（2026-12-30T19:59:15Z）仍為 queued（1 分 44 秒後查詢）；期間一次 dispatch run 曾短暫 in_progress 但被取消。
- 排查：GitHub Status API 顯示 Actions operational；job labels 正確（`windows-2022`）；不是 YAML 或 billing 設定（公開倉庫、Actions 已啟用）。查詢社群回報，2026-12-17～12-30 期間有多起公開倉庫的 hosted runner 無法取得、Linux/Windows 都卡在 queued 的案例：
  - https://github.com/orgs/community/discussions/216835 （Since December 30, 2026, both ubuntu-latest and windows-latest stuck）
  - https://github.com/orgs/community/discussions/216729 （stuck queued 12 days）
  - https://github.com/storytold/photocraft/issues/27626 （Windows jobs never get a runner, 2026-12-22）
- 結論：**GitHub 端 hosted runner 配置異常**，非本倉庫 workflow 問題；因此以第 4 節的乾淨 checkout 重跑 `cargo test --locked` + `cargo build --release --locked` 作為本地等效驗證。待 GitHub runner 恢復後，push 或 workflow_dispatch 即可自動重跑。
