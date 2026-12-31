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
| CPU 頻率 | CpuFresher 常駐輪詢，900 ms 一次、最小化也不停 | 無常駐輪詢；按「讀取 CPU 頻率」才讀，點核心再看可用頻率表 |
| 背景輪詢 | 其他分頁永久輪詢 | 無常駐輪詢，只在按「重新整理」或切分頁時讀取 |
| UI 阻塞 | 多處同步 adb、`CheckForIllegalCrossThreadCalls=false` | 所有 adb 在背景 Tokio runtime，UI 只收事件 |
| 首次可見視窗 | 0.8–1.2 s（量測副本） | 0.26 s（release、同機、真機） |

> 實測環境：Windows 11、Redmi Note 10 Pro（Android 13）USB 連線、SDK adb 37.0.3。`--diagnose` 量到：概覽 143 ms、第三方套件 49 個 241 ms、顯示設定 117 ms、截圖 647 ms。以上為同機量測，非跨機器 benchmark。

## 功能（v0.4.1，1:1 復刻進行中）

- **設備概覽**：品牌、型號、ODM 代號、Android 版本、API、ABI、SoC、主板 ID、內核版本、閃存 UFS/eMMC、開機天數時分、解析度、密度、序列號、建置編號、Fingerprint、電池摘要；多裝置下拉切換；快速重啟（系統／Bootloader／Fastbootd／Recovery／EDL（9008）／關機，皆有確認對話框）；原版「网络调试」無線 ADB（手機 IP → `adb tcpip 5555` → `adb connect`／`disconnect`）。
- **CPU 頻率**：按需讀取各核心目前頻率（`scaling_cur_freq`，MHz）；點擊某個核心顯示該核心的可用頻率表（`scaling_available_frequencies`）。沒有常駐輪詢執行緒。
- **應用管理**：全部／第三方／系統／已停用套件清單、搜尋、啟動、強制停止、啟用、停用、清除資料、保留資料卸載、解除安裝（目前使用者）、完全解除安裝、原版「卸载」分流（第三方 `adb uninstall`；系統套件依序通過三個原版警告後 `pm uninstall -k --user 0`）、軟體資訊、卸載鎖設定（API 25–35 的 `service call`）、版本命名的 APK 提取。破壞性動作需二次確認；成功操作寫入 `Log\history.txt`。
- **應用名稱與圖示**：選取套件後以背景 Job `pm path` → `adb pull` 到 `Cache\appmeta` → `apk-info` 解析 binary AndroidManifest／resources.arsc，取得 `application label`（中文名稱）與 PNG/WebP 圖示；若 manifest icon 是 adaptive XML，會自動從 APK 挑最高密度、非 foreground/background 的 legacy `mipmap` PNG/WebP。完成後刪除暫存 APK，結果在詳情與清單快取顯示。
- **原版批次與檔案流程**：Google 18 套件全選／批次啟用／禁用；前景套件／Activity 每秒輪詢與「自动填充」；原生多選 APK 安裝（關閉降級時不加 `-r`，開啟時 `-r -d`，SDK>33 加 `--bypass-low-target-sdk-block`）；多檔推送（`push`）、逐檔結果摘要與 `Log\file.txt`。
- **顯示與系統**：讀取與套用解析度（`wm size`）、密度 DPI／dp 換算（`round(width*160/dp)`，顯示最小寬度 dp）、字體縮放、三種動畫縮放、螢幕逾時；解析度／密度有確認與重置。原版按鍵模擬（主頁／返回／多任務／鎖屏左鍵電源右鍵關機選單／靜音 164／音量）與手機端 `screencap -p /sdcard/<time>.png` 截屏，可設定推送到 `Screenshots`、推送後刪除，右鍵開資料夾。
- **電池**：電量、狀態、電源、溫度、電壓；可模擬電量、溫度、AC／USB／無線充電、非充電（`dumpsys battery set ...`），可一鍵重置。
- **電池自動統計**：可選 1/3/5/10/30/60 秒間隔，輸出 CSV `時間,電量,溫度[,功率W]`；勾選功率前檢查 `com.jamcz.powerdumper` 是否安裝與目前是否無線 ADB（原版限制），成功後先 `am force-stop` 再以原版不帶 `-s` 的 `am start -n` 啟動功率計 App；表頭依是否記錄功率切為「时间, 电量, 温度」或「时间, 电量, 温度, 功率」；按鈕開始／停止，離線或錯誤自動停止。
- **系統介面**：隱藏狀態欄圖示（聲音／電池／時間／信號／無線／鬧鐘／NFC／耳機／投射／飛行／藍牙／定位）、顯秒、隱藏左下角旋轉提示、沉浸導航欄／狀態欄／同時沉浸／全部恢復（可指定套件）、快捷設定圖示數量、圓角內容邊距、去除 WiFi 的 x／！。
- **ADB 終端**：可輸入完整 `adb` 命令（`adb devices`、`adb -s ... shell ...` 等）直接執行主機 adb；未以 `adb` 開頭時自動視為 `adb shell` 指令；可設定執行前清空輸出／執行後清空輸入。
- **軟體設定擴充**：允許降級安裝（`install -r -d`）、ADB 終端清空選項、預設啟動頁選擇。
- **截圖**：`adb exec-out screencap -p`，儲存 PNG 並在視窗內預覽。
- **控機腳本（原版 .bat 工作流）**：以 `<exeDir>\Script\*.bat` 為單位選擇、新建、刷新與編輯；輔助視窗「腳本控制／系統控制／軟體控制／按鍵模擬／觸摸模擬」把原版命令片段插入目前游標或取代選區，支援「自動延時」1 秒區塊；「保存并运行」以 UTF-8 無 BOM、CRLF 寫回並交給 Windows `cmd.exe` 執行。片段模板逐字保留原版的尾隨空格、`choice /t`、`goto` 迴圈標籤、`input text`、`screencap`、keyevent 164、長按同點 `input swipe`，以及 `Recovery/Fastboot` 不帶 `-s` 與「显秒」誤用開關等行為。
- **無級調節**：獨立分頁；字體縮放、視窗／過渡／程序動畫 0.04 步進滑桿（0–4x，放開即套用，无需确认）；鎖屏秒數輸入乘 1000 並二次確認。原版失效的 Window 動畫滑桿已修正並註明。
- **設定**：自訂 `adb.exe` 路徑或自動偵測、深色／淺色模式、原版五組主題配色循環（首次切換由主題 1 開始，CPU 頻率文字同步套用該主題 RGB）、原版 8 個預設啟動頁選項、推送目錄、截屏推送／刪除、終端清空、允許降級、設定檔位置。
- **關於**：原版 Main 11.0.0／ADB 1.0.41／.NET 4.7／MaterialSkin2 2.3.1 版本資訊、免責聲明、永久免費宣告、版權列、七個作者連結，以及 Rust 重製版 MITNC-1.1／專案資訊。

## v0.4.1 授權變更

- 專案授權由 MIT 改為 **MIT + No Capture License（MITNC-1.1）**，SPDX：`LicenseRef-MITNC-1.1`；`LICENSE` 為官方完整條文，著作權人為本專案 `iskshadow195563`。
- 以新授權重建預設 glow 與可選 wgpu 執行檔。

## v0.4.0 新增（1:1 復刻進行中）

- 新增「系統介面」分頁（狀態欄圖示黑名單／顯秒／旋轉提示／沉浸模式／快捷圖示數／圓角邊距／去除 WiFi 的 x 或！）。
- 電池模擬補齊 AC／USB／無線充電與非充電，新增電池自動統計 CSV 與可選充電功率記錄（`com.jamcz.powerdumper`）。
- ADB 終端可執行完整主機 adb 命令（含引號解析），兼容原本以 shell 指令輸入的方式。
- 軟體設定新增允許降級安裝、ADB 終端清空輸入／輸出、預設啟動頁。
- 重做「控机脚本」分頁為原版 `.bat` 檔案工作流：`Script` 目錄清單、選取載入、新建模板（名稱／作者／時間）、原版五個片段生成器、自動延時、選區取代語義、UTF-8 無 BOM／CRLF 存檔、`cmd.exe` 新控制台執行；首次進入提示 `assHelp` 並開啟原版 B 站教程連結。
- 應用管理新增 Google 18 套件批次、前景套件自動填充、原生多選安裝／推送、`Log\file.txt`、操作歷史、保留資料卸載、軟體資訊、卸載鎖、版本命名 APK 提取。
- 新增「無級調節」分頁（字體／三種動畫滑桿、鎖屏秒數）；首頁新增無線 ADB、Fastbootd。
- 顯示頁新增 DPI／dp 密度換算、最小寬度 dp、原版按鍵模擬，以及手機端時間命名截屏（可推送至 `Screenshots`、推送後刪除、右鍵開目錄）。
- 設定新增原版五組 Material 風格主題色循環與 8 個預設啟動頁選項（主页／软件管理／显示设置／系统界面／电池管理／无级调节／控机脚本／ADB终端）；關於頁補齊原版版本資訊、免責／永久免費／版權文案與七個可點擊作者連結。
- 系統介面首次進入 Android>10 顯示原版警告（ShowAndroid10 一次性）；去除 WiFi x/! 完成後顯示原版提示對話框。
- 應用管理的「卸载」按鈕改為原版分流：`pm list package -3`／`-s` 判斷第三方／系統／不存在；系統套件顯示三個原版警告，完全同意後才執行 `pm uninstall -k --user 0`，第三方用 `adb uninstall`。
- 分頁恢復為原版 10 頁順序（設備概覽、應用管理、顯示與系統、系統介面、電池、無級調節、控机脚本、ADB 終端、設定、關於）；Rust 額外的 `exec-out` 截圖預覽移到顯示控制內的「進階截圖預覽」視窗，不再佔用原版分頁。
- 首頁硬體資訊補齊：`ro.product.odm.name`、`/sys/devices/soc0/serial_number`、`uname -r`、`/proc/uptime`、`ls /dev/block` 的 UFS/eMMC 判斷，皆以並行 adb 查詢取得，失敗不影響其他概覽欄位。
- 電池自動統計的充電功率開關改為原版流程：必須使用無線 ADB、檢查 powerdumper App 是否安裝、啟動 App、失敗顯示「App未安装／请先安装《功率计》App」並恢復未勾選。
- 首次一次性提示：小米／Redmi／黑鯊裝置顯示原版 MIUI/HyperOS USB 安全設定提醒（`miSafeDebug`）；啟動滿約 10 秒顯示「本工具永久免费，谨防倒卖！」（`showAlwaysFreeDiag`），按「我了解这是免费软件」開啟官網與作者 B 站並永久關閉提示。
- 應用管理新增選取套件的名稱／圖示解析（`apk-info` 1.1.1，Apache-2.0）；以單一 APK 暫存解析避免整批拉取，PNG/WebP 圖示以 egui texture 顯示，失敗時快取 fallback 避免重試迴圈。
- Adaptive XML icon fallback：依密度（xxxhdpi→ldpi）、mipmap/drawable 與 launcher/icon 檔名排序，排除 foreground/background/monochrome/adaptive；真機 `com.android.shell` 已由 0 bytes 變為成功取得 138 bytes PNG。
- 設定預設值與原版對齊：`autoFill` 改為預設開啟，並以單元測試鎖定 `showAndroid10=true`、`showAlwaysFreeDiag=true`、`miSafeDebug=false`、`assHelp=false`、PushToPc 系列 false、`pushFilePath=/sdcard/`、`DThemeNum=3`、`StartPageIndex=0`。
- 本版仍在補齊原版 1:1 功能中；完整設定項（主題循環、CPU 間隔）、顯示控制 dp 換算／手機端截屏、應用圖示／中文名稱等尚在進行。

## v0.3.1 修正

- **移除失敗自動重試迴圈**：Display／Packages／Battery 初次自動載入失敗後以 `RetryLatch` 鎖定，不再每幀重送 adb；只有按手動重試按鈕或重新進入該分頁才再送一次。假 adb GUI 實測：進入顯示頁失敗後 4.8 秒內 settings get 呼叫數維持 1。
- **顯示頁避免誤寫**：顯示設定成功讀取前整個套用表單不顯示（只顯示「表單已停用」提示）；`screen_off_timeout` 無法解析（`null`／非數字）時為未知 `Option::None`，不再轉成 0，該逾時欄位停用套用。
- **終端／腳本輸出截尾安全**：改以 `trim_output_tail` 找合法 UTF-8 字元邊界再截尾，多位元組中文不會 panic。
- **只允許在線裝置**：裝置下拉只列 `state == device` 的裝置；`can_operate` 要求選中裝置在線，offline／unauthorized 不可操作。

## v0.3.0 修正與新增

- 螢幕逾時改用毫秒儲存與回填，保留 Android 的 `2147483647 ms`（永不）；新增「設為永不」按鈕，不再被 clamp 成 30 分鐘。
- 套件操作（停用／清除資料／卸載／安裝／提取等）改為單一進行中：操作與重新載入期間按鈕停用、顯示進度，不再有同 topic 回應被 latest-only 丟棄而無成功／錯誤回饋的情況。
- 狀態列改為兩行：第一行完整顯示結果（超長自動省略並提供 hover tooltip），第二行左側 adb 路徑、右側背景工作數，不再重疊。
- 新增「腳本與模擬」分頁（多行 shell 腳本、按鍵／觸控模擬）與 EDL 重啟按鈕。

## 下載與執行

- 需求：Windows 10／11（64 位元）、Rust 產生的單一 `gaoji-toolkit.exe`。
- 需要 `adb.exe`：放在 exe 同目錄、或 PATH、或 Android SDK 的 `platform-tools`（`ANDROID_HOME`、`%LOCALAPPDATA%\Android\Sdk\platform-tools`），也可在「設定」手動指定。
- 手機開啟「開發者選項 → USB 偵錯」，接線後在手機允許偵錯金鑰。
- 從 GitHub Releases 下載 `gaoji-toolkit.exe` 直接執行（無需安裝）。
- 最新 **v0.4.1**：https://github.com/iskshadow195563/gaoji-toolkit-rs/releases/tag/v0.4.1（zip 內含預設 `gaoji-toolkit.exe` 與白窗環境用的 `gaoji-toolkit-wgpu.exe`，採用 MITNC-1.1 授權）。

### GUI 白窗時的替代渲染器

預設使用 eframe 的 OpenGL（glow）renderer。若在特定遠端桌面／顯卡環境出現 client area 全白、但程式仍持續執行與 adb 輪詢的情況，可改用可選的 wgpu（DX12）renderer 建置：

```powershell
cargo build --release --features wgpu_renderer
```

本環境曾出現 glow 白窗（連未修改的舊 v0.3.1 binary 也相同）；本輪已用 `wgpu_renderer` 成功驗證七個原版分頁的 release GUI 截圖（`target/gui_*_wgpu.png`，本機產物）。

> 注意：本工具部分功能會修改手機系統設定（解析度、密度、動畫、電池模擬）或移除／停用應用程式。使用前請自行備份；每個破壞性動作都有確認對話框。

## 從原始碼建置

```powershell
cargo test
cargo build --release
# 產物：target\release\gaoji-toolkit.exe

# 不開 GUI，直接驗證後端與真機（需已接手機）
cargo run -- --diagnose

# 真機端到端自測：唯讀查詢 + 截圖檔 + 提取 APK + 可還原電池模擬 + 同值設定寫入
cargo run -- --selftest-device
```

`cargo test` 包含 40 個單元測試、25 個假 adb 整合測試與 1 個 APK metadata fixture 整合測試（共 66 passed；原版模板／片段精確字串、選區取代、ScriptStore、操作歷史、Google 18 項、前景解析、無線 ADB、安裝／推送批次、降級與 bypass 旗標、版本提取、軟體資訊、卸載鎖 service call、智能卸載分流、powerdumper 啟動檢查、小米品牌判斷、無級調節換算、DPI／dp 換算、五組主題色表、原版 10 分頁順序、硬體資訊解析（開機時間／UFS）、APK label 解析、adaptive icon 選擇、設定預設值、手機截屏 pull/rm、命令建構、逾時、UTF-8 截尾、在線裝置判斷等）。假 adb 由 `src/bin/fake-adb.rs` 編譯，只作為測試替身，不會進入 Release 的 `gaoji-toolkit.exe`。

需求：Rust 1.80+（本專案以 1.98 編譯）。Windows 上用 MSVC 或 GNU 工具鏈皆可；GitHub Actions 使用 `windows-latest` 預設 MSVC。

## 專案結構

```
src/
  main.rs    程式入口、eframe 啟動、--diagnose、--selftest-device
  lib.rs     函式庫入口（供二進位與整合測試共用）
  ui.rs      egui 介面（8 個分頁）、事件處理、請求世代、設定檔
  adb.rs     AdbClient：非同步 direct adb.exe 呼叫、逾時、裝置／概覽／CPU頻率／套件／截圖
  jobs.rs    背景工作（Job）、請求信封（Request/Response）、RequestTracker（世代過濾）
  model.rs   裝置、電池、顯示、概覽資料結構與輸出解析器
  bin/fake-adb.rs  測試用假 adb（依 sidecar JSON 規則回應）
tests/
  adb_integration.rs  10 個假 adb 整合測試
scripts/
  gui_smoke.py  Windows GUI 冒煙測試（啟動、抓主視窗截圖、關閉）
.github/workflows/build.yml  GitHub Actions：測試＋release 建置＋artifact
```

## 設計重點

1. **直接執行 adb.exe，不經 cmd.exe**：`build_command()` 只呼叫真正的 adb 執行檔，並設定 `CREATE_NO_WINDOW`，GUI 下不閃黑窗。
2. **Tokio 背景 runtime**：UI 只透過兩個 channel 與 worker 溝通；每條命令有 `tokio::time::timeout`，逾時丟棄 future 時 `kill_on_drop(true)` 會終止 adb 子程序。
3. **並行讀取裝置資訊**：`overview()` 用 `tokio::try_join!` 同時跑四條 adb，不再串行。
4. **無常駐輪詢**：不啟動任何 CPU 頻率執行緒；CPU 頻率只在按「讀取 CPU 頻率」時讀取，切到「顯示與系統」才讀顯示設定，切到應用管理才讀套件清單。
5. **輸入驗證**：套件名稱在提取 APK 前檢查；解析度格式在套用前檢查；設定中的自訂 adb 路徑必須存在，否則拒絕儲存並清除失效狀態。
6. **過期事件隔離（v0.2.0）**：每個工作帶 `Request { id, topic }`，UI 的 `RequestTracker` 只接受每個主題最新的回應；切換裝置或清除狀態時丟棄所有裝置主題，且 Action／Install／Extract／Screenshot／Reboot 事件都攜帶 `serial` 並在 UI 再核對目前裝置，避免裝置 A 的延遲結果污染裝置 B。

## 已知差異與刻意不復刻（v0.4.1）

- 原版永久常駐 CPU 輪詢不恢復；本專案維持非同步直連 adb、CPU 頻率按需讀取，避免背景耗電與額外 adb 子程序。
- 原版隱藏透明度、死控件、空事件重載與電池精簡版面 bug 等不可正常操作／破壞性行為不刻意復刻。
- 電池模擬屬測試用途，部分廠商 ROM 可能忽略；可用「重置電池狀態」還原。
- APK 圖示支援 PNG/WebP；adaptive XML icon 會 fallback 至 legacy mipmap PNG/WebP，若 APK 只有純 XML／monochrome 圖示則僅顯示名稱。
- 預設使用 OpenGL(glow) renderer；若特定環境白窗，請改用 wgpu 版本（見上節）。
- 本重製為功能性復刻，非逐位元組 UI 外觀或原版 bug 重現。

## 授權與致謝

**MIT + No Capture License（MITNC-1.1，SPDX：`LicenseRef-MITNC-1.1`）**，完整條文見 [LICENSE](LICENSE)。NC 指 **No Capture**，不是 Non-Commercial；本授權為 Source-Available License，非 OSI 開源授權。原條文由 The Shop 維護：https://github.com/the-shop/mitnc 。敬請保留原版作者 CzJam／Jamcz.com 的署名資訊；本專案是獨立的行為重寫，與原作者無關。
