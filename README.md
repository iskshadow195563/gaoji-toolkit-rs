# 搞機工具箱 · Rust 重製版（gaoji-toolkit-rs）

以 **Rust + egui/eframe** 獨立重寫的 Android ADB 桌面工具，取代原版以 VB.NET WinForms 撰寫的「搞机工具箱 v11.0.0」（原作 CzJam／Jamcz.com，版本 11.0.0.0，最後檔案日期 2025-09-07）。本專案不包含原版執行檔、圖示、資源或 adb 二進位檔，使用系統或設定指定的 `adb.exe`。

## 為何重寫

原版反編譯後確認的效能問題：

- 每個 adb 指令都經 `cmd.exe /c adb ...` 同步執行，且阻塞讀取輸出；`Main.cs` 有 183 處這種呼叫。
- 啟動時 `ConnDevice_SelectedIndexChanged` 與 `Main_Load` 會各起一個 `GetDeviceData`，合計約 41–43 條 adb 指令擠在頭幾秒。
- `CpuFresher()` 是永久迴圈：預設每 900 ms 起一次 `cmd.exe + adb.exe` 讀 CPU 頻率，最小化也不停。
- 「軟件管理」分頁每秒再跑 2 次 `dumpsys window`；UI 執行緒在多個事件中直接做同步 adb。

Rust 版的對應設計：

| 項目 | 原版 VB.NET | Rust 版 |
|---|---|---|
| adb 呼叫 | `cmd.exe /c adb` 串行阻塞 | 直接 `tokio::process::Command` 執行 `adb.exe`，逾時可中止 |
| 裝置概覽 | 1 個 `GetDeviceData` 約 19–20 條串行命令，啟動時甚至跑 2 個 | 4 條 adb 並行（`getprop`／`wm size`／`wm density`／`dumpsys battery`），真機實測 143 ms |
| 背景輪詢 | CpuFresher 900 ms forever | 無常駐輪詢，只在按「重新整理」或切分頁時讀取 |
| UI 阻塞 | 多處同步 adb、`CheckForIllegalCrossThreadCalls=false` | 所有 adb 在背景 Tokio runtime，UI 只收事件 |
| 首次可見視窗 | 0.8–1.2 s（量測副本） | 0.26 s（release、同機、真機） |

> 實測環境：Windows 11、Redmi Note 10 Pro（Android 13）USB 連線、SDK adb 37.0.3。`--diagnose` 量到：概覽 143 ms、第三方套件 49 個 241 ms、顯示設定 117 ms、截圖 647 ms。以上為同機量測，非跨機器 benchmark。

## 功能（v0.1.0）

- **設備概覽**：品牌、型號、Android 版本、API、ABI、SoC、解析度、密度、序列號、建置編號、Fingerprint、電池摘要；多裝置下拉切換；快速重啟（系統／Bootloader／Recovery／關機，皆有確認對話框）。
- **應用管理**：全部／第三方／系統／已停用套件清單、搜尋、啟動、強制停止、啟用、停用、清除資料、解除安裝（目前使用者）、完全解除安裝、提取 APK、安裝 APK。破壞性動作需二次確認。
- **顯示與系統**：讀取與套用解析度（`wm size`）、密度（`wm density`）、字體縮放、三種動畫縮放、螢幕逾時；解析度／密度有確認與重置。
- **電池**：電量、狀態、電源、溫度、電壓；可模擬電量與溫度（`dumpsys battery set ...`），可一鍵重置。
- **截圖**：`adb exec-out screencap -p`，儲存 PNG 並在視窗內預覽。
- **ADB 終端**：直接執行 `adb -s <裝置> shell <指令>`，顯示輸出、可清空。
- **設定**：自訂 `adb.exe` 路徑或自動偵測、深色／淺色模式、設定檔位置。

## 下載與執行

- 需求：Windows 10／11（64 位元）、Rust 產生的單一 `gaoji-toolkit.exe`。
- 需要 `adb.exe`：放在 exe 同目錄、或 PATH、或 Android SDK 的 `platform-tools`（`ANDROID_HOME`、`%LOCALAPPDATA%\Android\Sdk\platform-tools`），也可在「設定」手動指定。
- 手機開啟「開發者選項 → USB 偵錯」，接線後在手機允許偵錯金鑰。
- 從 GitHub Releases 下載 `gaoji-toolkit.exe` 直接執行（無需安裝）。

> 注意：本工具部分功能會修改手機系統設定（解析度、密度、動畫、電池模擬）或移除／停用應用程式。使用前請自行備份；每個破壞性動作都有確認對話框。

## 從原始碼建置

```powershell
cargo test
cargo build --release
# 產物：target\release\gaoji-toolkit.exe

# 不開 GUI，直接驗證後端與真機（需已接手機）
cargo run -- --diagnose
```

需求：Rust 1.80+（本專案以 1.98 編譯）。Windows 上用 MSVC 或 GNU 工具鏈皆可；GitHub Actions 使用 `windows-latest` 預設 MSVC。

## 專案結構

```
src/
  main.rs    程式入口、eframe 啟動、--diagnose 後端自測
  ui.rs      egui 介面（8 個分頁）、事件處理、設定檔
  adb.rs     AdbClient：非同步 direct adb.exe 呼叫、逾時、裝置／概覽／套件／截圖
  jobs.rs    背景工作（Job）與回傳事件（Event）
  model.rs   裝置、電池、顯示、概覽資料結構與輸出解析器（含單元測試）
scripts/
  gui_smoke.py  Windows GUI 冒煙測試（啟動、抓主視窗截圖、關閉）
.github/workflows/build.yml  GitHub Actions：測試＋release 建置＋artifact
```

## 設計重點

1. **直接執行 adb.exe，不經 cmd.exe**：`build_command()` 只呼叫真正的 adb 執行檔，並設定 `CREATE_NO_WINDOW`，GUI 下不閃黑窗。
2. **Tokio 背景 runtime**：UI 只透過兩個 channel 與 worker 溝通；每條命令有 `tokio::time::timeout`，逾時丟棄 future 時 `kill_on_drop(true)` 會終止 adb 子程序。
3. **並行讀取裝置資訊**：`overview()` 用 `tokio::try_join!` 同時跑四條 adb，不再串行。
4. **無常駐輪詢**：不啟動任何 CPU 頻率執行緒；切到「顯示與系統」才讀顯示設定，切到應用管理才讀套件清單。
5. **輸入驗證**：套件名稱在提取 APK 前檢查；解析度格式在套用前檢查。

## 已知限制（v0.1.0）

- 只支援 ADB 模式（USB／無線 adb），不支援原版的 Fastboot 模式、EDL、腳本模擬器、按鍵模擬、無級調節等進階功能。
- 應用管理只顯示套件名稱，不載入應用圖示與中文名稱（避免每列 `dumpsys package`，保持速度）。
- 截圖為全螢幕 PNG；無原版的區域截圖與長截圖。
- 目前未做多語言切換（介面為繁體中文）。
- 電池模擬屬測試用途，部分廠商 ROM 可能忽略；可用「重置電池狀態」還原。

## 授權與致謝

MIT License（見 [LICENSE](LICENSE)）。敬請保留原版作者 CzJam／Jamcz.com 的署名資訊；本專案是獨立的行為重寫，與原作者無關。
