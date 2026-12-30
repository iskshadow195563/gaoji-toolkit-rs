# 搞机工具箱 v11 — Main 表單 1:1 復刻規格盤點

> 盤點對象：`D:\DeepSeek_harness_Workplace\gaoji-toolbox\_re\src\` 的反編譯 C# 與 `.resx`。  
> 對照實作：`D:\DeepSeek_harness_Workplace\gaoji-toolkit-rs\src\`（以下稱「Rust 版」）。  
> 本文只記錄原版實際行為與 Rust 版差異，不修改任何 Rust 程式碼或原版檔案。  
> 行號均以 `搞机工具箱\Main.cs`（10,112 行）為準；UI 文字大多來自 `搞机工具箱.Main.resx`。

## 0. 全域結論與閱讀方式

### 0.1 原版基本資料

- 表單標題：`搞机工具箱 - 全安卓通用免ROOT玩机神器`。
- 版本字串：`Main：11.0.0`、`ADB：1.0.41(35.0.2-12147458)`、`.NET：4.7`、`MaterialSkin2：2.3.1`。
- 主表單為 MaterialSkin `MaterialForm`；十個分頁在 `MaterialTabControl1` 的實際順序是：

| SelectedIndex | 控件 | 標題 | 備註 |
|---:|---|---|---|
| 0 | `TabPage1` | 主页 | 裝置與快速重啟 |
| 1 | `TabPage2` | 软件管理 | 套件、安裝、推檔 |
| 2 | `TabPage4` | 显示控制 | 解析度、密度、按鍵、截屏 |
| 3 | `TabPage3` | 系统界面 | 狀態欄圖示、沉浸、QQS 數量 |
| 4 | `TabPage10` | 电池管理 | 模擬、統計、原始 battery dump |
| 5 | `TabPage5` | 无级调节 | 字體、動畫、鎖屏時間 |
| 6 | `TabPage6` | 控机脚本 | `.bat` 編輯、執行與生成器 |
| 7 | `TabPage7` | ADB终端 | 任意 adb 指令 |
| 8 | `TabPage9` | 软件设置 | 啟動頁、刷新率、截屏/安裝/終端選項 |
| 9 | `TabPage8` | 关于 | 版本、免責、作者連結 |

- 控件事件不是在 `InitializeComponent` 中直接接線，而是由各屬性的 setter 接線（`Main.cs:597-4684`）；`InitializeComponent` 位於 `Main.cs:7157-10112`。
- 所有靜態 UI 文字列於下列各分頁的「UI 控件」表；省略號（`...`）只出現於動態 `Loading...` 或本文為了版面縮寫時，實際原文均完整列出。

### 0.2 狀態標記定義

- **Rust 版目前有**：功能與原版大致等價，或原版死碼不算功能。
- **Rust 版缺**：Rust 完全沒有可觸達的對應能力。
- **Rust 版行為不同**：有相近能力，但命令、流程、持久化、確認或 UI 模型不同。
- 下文每節最後的對照表均使用這三個標記。

### 0.3 原版命令執行層（`runCmd.cs`）

所有原版命令最終幾乎都走 `runCmd.SC`（`runCmd.cs:18-34`）：

```text
cmd.exe /c <完整命令字串>
```

特性：

1. `UseShellExecute=false`、`CreateNoWindow=true`，同步阻塞讀 stdout；**不檢查 exit code**，只回傳 stdout 字串。
2. stderr 有重新導向，但未讀取；正常情況下只靠命令內的 `2>>` 或 `| findstr` 處理。某些大量 stderr 的命令有死鎖風險。
3. 因此 `adb ... shell dumpsys ... | findstr ...` 的 `|`、`findstr`、`2>>` 都在 **Windows 端**由 `cmd.exe` 執行，不是在 Android 裝置端。Rust 直呼 adb 時必須自行在本機過濾 stdout。
4. `adb -s <serial> shell reboot -p` 等命令皆不等待裝置重連結果。
5. `runCmd.InputKeyevent` / `InputLongKeyevent`（`runCmd.cs:45-53`）改用 `Interaction.Shell("cmd /c adb ...")`，背景啟動，不讀輸出。
6. `runCmd.JumpWeb`（`runCmd.cs:36-43`）使用 `ShellExecuteA("open", url, ...)` 開系統瀏覽器。
7. `runCmd.GetPkg`（`runCmd.cs:55-87`）：執行 `adb -s <serial> shell dumpsys window | findstr mCurrentFocus`，以 `/` 分割；`pkg=true` 取第一段再以 `"u0 "` 分割取最後一段（套件名）；`pkg=false` 取第二段並移除 `}`（Activity 名）；失敗回 `"获取中..."`。
8. `runCmd.CurrentMode`（`runCmd.cs:89-97`）：只看 `adb devices` 回傳字串最後 10 個字元是否以 `device` 開頭；是則回 `"adb"`，否則 `"nodevices"`。不會真正執行 `fastboot devices`。
9. `runCmd.GetTime`（`runCmd.cs:99-102`）：整數運算回傳 `「<天>天<時>時<分>分」`，不顯示秒；等價於 `days=seconds/86400`、`hours=(seconds%86400)/3600`、`minutes=(seconds%3600)/60`（原碼先 `Round` 再整除，但輸入為整數秒）。
10. `runCmd.WriteLog`（`runCmd.cs:114-117`）：回傳 `"\r\n" + DateTime.Now.ToString("yyyy-MM-dd_HH:mm:ss") + "     " + op + "     " + pkg`。
11. `runCmd.Msgbox2`（`runCmd.cs:104-107`）是 MaterialDialog；`"OK"` 代表第一個（主要）按鈕，`"Cancel"` 代表第二個按鈕。`cancel=true` 時才有第二顆按鈕。
12. `runCmd.SnackBar`（`runCmd.cs:109-112`）：預設顯示 3000 ms。
13. `runCmd.CheckConnection`（`runCmd.cs:120-140`）：若 `CurrentMode()=="nodevices"`，顯示「未检测到设备 / 连接教程可查看目录下【连接教程.bat】。点击【重新连接】重试」，主按鈕「重新连接」，次按鈕「退出软件」；按退出即 `EndApp()`，按重新连接則在 while 中重問直到不是 nodevices。

### 0.4 原版跨頁狀態、Timer 與執行緒

- 表單欄位（`Main.cs:22-69`、建構子 `4686-4696`）：
  - `cpu` / `Arr`：暫存命令輸出。
  - `battPer`、`over14`、`apkPath`、`serio`、`resu`、`absPath = exeDir\ApkExt\`。
  - `opa`：載入自 `windowOpc`，但沒有被賦值給 `Form.Opacity`，且相關控件隱藏（死功能）。
  - `autoFill`：讀入但實際 AutoFill 由 `AutoFillPkg.Checked` 決定。
  - `freshSpeed`：載入 `freshCpuSpeed`（預設 1000），供 CPU 執行緒 `Sleep(freshSpeed * 0.9)`。
  - `colorNum = 0`：主題切換序號，從頭開始而非目前主題。
  - `n`：**全域共用計數器**，同時被 `TimerDiag_Tick` 每秒遞增、`BatStaStart_Click` 與其 Timer 奇偶判斷、Scripts 分頁初始化使用。這是原版多個 bug 的來源。
  - `time`：電池統計經過秒數，獨立於 `n`。
  - `defPage`：目前選擇的預設啟動頁；`DSPI` 更改時更新。
- Timer：
  - `TimerDiag.Interval = 1000`（`Main.cs:10049`），`Main_Load` 設 `Enabled=true`，持續整個程式生命。
  - `TimerBat.Interval = 1000`（`Main.cs:10048`），預設不啟用，只有 `BatStaStart_Click` 啟停。
- 原版把多個事件放在 `Thread` 中同步跑 adb，並以 `Control.CheckForIllegalCrossThreadCalls=false` 直接改 UI；`ReadAct`、`GetBatInfo` 是離開分頁後停止的迴圈，`CpuFresher` 則是永不停止的迴圈。
- `over14`：`GetDeviceData` 讀 `ro.build.version.sdk` 後，若 `> 33` 設為字串 `" --bypass-low-target-sdk-block "`，否則設為 `" "`；只供 `install` 使用。
- `TimerDiag_Tick`（`6702-6716`）：`n++`；當 `n==10 && showAlwaysFreeDiag`，彈出「本工具永久免费，谨防倒卖！」/「点击【我了解这是免费软件】查看官网与作者主页，且下次不再提示」對話框，主按鈕「我了解这是免费软件」，並開 `https://www.jamcz.com` 與 `https://space.bilibili.com/251013709`，設 `showAlwaysFreeDiag=false` 並 Save。因為 `n` 被其他流程重設/修改，觸發時機不保證正好開機第 10 秒。

---

## 1. TabPage1 — 主页（SelectedIndex 0）

### 1.1 UI 控件

| 控件 | 類型 | 資源文字 / Hint / 選項 | 行為/備註 |
|---|---|---|---|
| `TabPage1` | TabPage | `主页` | 進入時檢查連線並 `GetDeviceData()` |
| `MaterialLabel1` | MaterialLabel | `设备列表` | 裝置列表區標題 |
| `MaterialLabel2` | MaterialLabel | `快速重启` | 快速重啟區標題 |
| `ConnText` | MaterialLabel | `设备信息` | 動態變成 `设备信息：<model>` |
| `ComboBox1` | ComboBox | 無文字 | 未綁事件、未讀寫；無作用 |
| `ConnDevice` | MaterialComboBox | Hint `已连接设备` | 裝置下拉；`StartIndex=-1`，DataSource 由 `adb devices` 解析 |
| `RefreshDevices` | MaterialButton | `刷新` | 重新讀取裝置清單 |
| `LANDebug` | MaterialButton | 初始 `无线调试`；連線字串含 `:` 或 `tcp` 時為 `断开` | 啟動/斷開無線 ADB |
| `RebootBtn` | MaterialButton | `重启` | 實際快速重啟按鈕 |
| `MaterialButton5` | MaterialButton | `重启(Reboot)` | **未綁事件、未接線；視覺上的重複按鈕** |
| `FBBtn` | MaterialButton | `Fastboot` | `reboot bootloader` |
| `RecBtn` | MaterialButton | `Recovery` | `reboot recovery` |
| `FBDBtn` | MaterialButton | `Fastbootd` | `reboot fastboot` |
| `DownBtn` | MaterialButton | `EDL` | `reboot edl` |
| `PowerBtn` | MaterialButton | `关机` | `reboot -p` |
| `MaterialCard3` | MaterialCard | 無文字 | 裝置資訊/CPU 卡片 |
| `cpu0Data`、`cpu1Data`、`cpu2Data`、`cpu3Data`、`cpu4Data`、`cpu5Data`、`cpu6Data`、`cpu7Data`、`cpu8Data`、`cpu9Data`、`cpu10Data`、`cpu11Data` | MaterialLabel ×12 | 初始 `Loading...` | 動態 `CPU n: <MHz>`；點擊看可用頻率表 |
| `batLabel` | MaterialLabel | 初始 `Loading...` | 電池摘要 |
| `startuplabel` | MaterialLabel | 初始 `Loading...` | 已開機時間 |
| `buildLabel` | MaterialLabel | 初始 `Loading...` | Fingerprint |
| `resoLabel` | MaterialLabel | 初始 `Loading...` | 顯示尺寸 + density |
| `socLabel` | MaterialLabel | 初始 `Loading...` | SoC 平台 |
| `romLabel` | MaterialLabel | 初始 `Loading...` | UFS/eMMC |
| `linuxLabel` | MaterialLabel | 初始 `Loading...` | 內核版本 |
| `archLabel` | MaterialLabel | 初始 `Loading...` | ABI |
| `serialLabel` | MaterialLabel | 初始 `Loading...` | 主板 ID |
| `androidLabel` | MaterialLabel | 初始 `Loading...` | Android/API |
| `odmLabel` | MaterialLabel | 初始 `Loading...` | `ro.product.odm.name` |
| `modelLabel` | MaterialLabel | 初始 `Loading...` | `ro.product.model` |
| `brandlabel` | MaterialLabel | 初始 `Loading...` | `ro.product.brand` |

### 1.2 載入、刷新、輪詢

#### `Main_Load`（`Main.cs:4699-4774`）

1. 依主要螢幕大小把視窗定位在 `(round(width*0.3), round(height*0.25))`。
2. 檢查目前工作目錄（`FileSystem.Dir`）是否有 `AdbWinApi.dll`、`adb.exe`、`AdbWinUsbApi.dll`、`Connector.cmd`；缺任一個彈「无法启动 / 运行组件缺失！请完整解压后再运行！」/「退出软件」，然後結束程式。
3. 十個 TabPage 背景色設 `WhiteSmoke`；`xpkjWidth=960`；視窗 960×580。
4. `runCmd.CheckConnection(this)`；沒有 ADB 裝置時可能直接結束程式或循環要求重試。
5. 若 `ConnDevice.Text` 含 `:` 或 `tcp` 則 `LANDebug.Text="断开"`，否則「网络调试」。
6. 執行 `adb devices`，移除 `List of devices attached`、`device`、`\r\n` 後以 tab 分割填入 `ConnDevice.DataSource`。
7. `defPage = StartPageIndex`；`DSPI.StartIndex=defPage`；`MaterialTabControl1.SelectedIndex=defPage`。若 `defPage==0`，這裡會先啟動一次 `new Thread(GetDeviceData).Start()`；設定 `SelectedIndex` 又可能觸發 `TabControl1_SelectedIndexChanged` 的 case 0，因此啟動時可能同時有兩條 `GetDeviceData` 執行緒（原版啟動流量偏高的原因之一）。
8. **無條件啟動** `new Thread(CpuFresher).Start()`（背景CPU 頻率輪詢，永不停止）。
9. `FreshSpeedText.Text = freshSpeed`；依 `DThemeNum`（1–5）套用主題與 `ChangeCpuInfoColor`。
10. `TimerDiag.Enabled=true`。

#### `Main_Load2`（`4930-4934`）

表單 `Activated` 事件：每次視窗重新取得焦點都把 `Height=580`、`Width=xpkjWidth`。`Label36_Click` 把 `xpkjWidth` 改成 450 後，最小化再恢復，是以此回套縮小寬度。

#### `GetDeviceData`（`4776-4928`）

以 `ConnDevice.Text` 為序號，逐條同步命令（`runCmd.SC`）並更新卡片：

| UI 欄位 | 命令 | 解析/輸出 |
|---|---|---|
| `brandlabel` | `adb -s <serial> shell getprop ro.product.brand` | `品牌：` + 原樣 stdout |
| `modelLabel` | `adb -s <serial> shell getprop ro.product.model` | `型号：` + 原樣 stdout |
| `odmLabel` | `adb -s <serial> shell getprop ro.product.odm.name` | `代号：` + 原樣 stdout |
| `androidLabel` | `adb -s <serial> shell getprop ro.build.version.sdk`，再 `... getprop ro.build.version.release` | `系统：Android <release 去掉所有\r\n>(API<整數 sdk>)`；`sdk > 33` 時 `over14=" --bypass-low-target-sdk-block "`，否則 `over14=" "` |
| `serialLabel` | `adb -s <serial> shell cat /sys/devices/soc0/serial_number` | 空字串→`主板id：N/A`；否則 `主板id：<stdout>` |
| `socLabel` | `adb -s <serial> shell cat /proc/cpuinfo \| findstr Hardware` | 以 `:` 分割取第 2 段→`平台：<值>`；例外時改跑 `... shell uname -m`，標籤改成 `系统架构：<值>` |
| `buildLabel` | `adb -s <serial> shell getprop ro.build.fingerprint` | `编译版本：` + 原樣 stdout |
| `linuxLabel` | `adb -s <serial> shell uname -r` | `内核版本：<唯一行>` |
| `archLabel` | `adb -s <serial> shell getprop ro.product.cpu.abi` | `CPU架构：` + 值 |
| （供 resoLabel） | `adb -s <serial> shell wm density` | 若含 `Override density` 取 `Override density: ` 後；否則去 `Physical density: ` 與 CRLF；失敗 N/A |
| `resoLabel` | `adb -s <serial> shell wm size` | 含 `Override size` 取 `Override size: ` 後；否則去 `Physical size: `；輸出 `显示信息：<size>(<dpi>dpi)` |
| `romLabel` | `adb -s <serial> shell ls /dev/block` | stdout 含 `sda` → `闪存类型：UFS`，否則 `闪存类型：eMMC` |
| `startuplabel` | `adb -s <serial> shell cat /proc/uptime` | 取第一個空白前整數秒，`runCmd.GetTime` → `已开机：<天>天<時>時<分>分` |
| `batLabel` | 三條：`... shell dumpsys battery \| findstr level`、`... \| findstr voltage`、`... \| findstr temp` | 見下方「電池摘要」 |

電池摘要的特殊解析：

- `level`：以 `:` 分割取第 2 段並轉整數。
- `voltage`：以 `"voltage: "` 分割。若整段輸出包含 `Max charging voltage:`，取 index 2；否則取 index 1；去掉 `voltage:`、轉 double 後 `/1000` 得 V。
- `temp`：以 `"temperature:"` 分割取第 2 段轉 double 後 `/10` 得 ℃。
- 輸出：`电池信息：<level>%  <voltage>V  <temp>℃`。
- 任何例外→`电池信息：N/A`。

小米首次提示（`4915-4927`）：

- 在 `miSafeDebug == false` 時，讀 `getprop ro.product.brand`；若包含 `Redmi`、`Xiaomi` 或 `BlackShark`：
  - `TimerDiag.Enabled=false`（暫停免費提示 Timer）。
  - 對話框「小米手机注意事项 / MIUI或HyperOS系统还需打开USB调试（安全设置），USB安装，才可使用本工具全部功能！」/「知道了」。
  - `n = 3`（此舉會影響後續 `TimerDiag` 與電池自動統計的奇偶判斷）。
  - `TimerDiag.Enabled=true`。
- 無論是否小米，都設 `miSafeDebug=true` 並 Save。

#### CPU 頻率背景輪詢：`CpuFresher`（`6718-6746`）

- `while(true)`：
  1. `Thread.Sleep(freshSpeed * 0.9)`；`freshSpeed` 預設字串 `"1000"`，即預設睡 900 ms。設定分頁可改成任意整數/可轉數字的字串，無下限（低於 1000 只警告）。
  2. 執行 `adb -s <serial> shell cat /sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq`。
  3. 以 `\r\n` 分割，對 `cpu0Data`…`cpu11Data`：取第 i 段轉 double、除以 1000、四捨五入成整數 → `CPU i: <MHz> MHz`，並設 `Visible=true`。
  4. 遇例外就將該 Label `Visible=false`，並設 `buildLabel.Width=725`。
- 不看目前分頁、不看最小化、無取消機制；切換裝置後仍繼續對「當時的 `ConnDevice.Text`」讀取。

#### 可用頻率表：`ShowFreqTable(int cpu)`（`7119-7138`）

- 由 `cpu0Data_Click`…`cpu11Data_Click`（`6812-6870`）呼叫。
- 顯示 `LongMsgBox`，標題 `CPU <n> 频率表`。
- 命令：`adb -s <serial> shell cat /sys/devices/system/cpu/cpu<n>/cpufreq/scaling_available_frequencies`。
- 移除所有 `\r\n`，以空白分割；`num = UBound(array) - 1`，逐項 `Round(khz/1000)` 加 `\r\n`，所以**最後一個頻率不會顯示**（原版 off-by-one）。
- 首行標題 `CPU <n> 频率表(MHz)\r\n\r\n`；視窗尺寸設為控制項寬減 240、高加 50。

#### 裝置切換與刷新

- `ConnDevice_SelectedIndexChanged`（`7002-7016`）：啟動 `GetDeviceData` 執行緒；依 `:`/`tcp` 更新 `LANDebug.Text`；`ConnText.Text = "设备信息：" + getprop ro.product.model`。
- `RefreshDevices_Click`（`7018-7032`）：先 `CheckConnection`；若 `CurrentMode()=="adb"` 重跑 `adb devices` 解析並重設 `ConnDevice.DataSource`；再啟動 `GetDeviceData`；更新 `ConnText` 為目前 model。
- `LANDebug_Click`（`6641-6651`）與 `RunLABADB`（`6653-6669`）：
  - 若 `LANDebug.Text=="断开"` 且 `adb -s <serial> disconnect <serial>` 回傳含 `disconnected`：對話框「完成 / 已断开 <serial>。请重启软件！」/「确定」/「退出软件」，按第一個（OK）後直接 `EndApp()`；否則 `EndApp()`。
  - 否則 `LANDebug.Text="连接中..."`，啟動 `RunLABADB` 執行緒，然後立刻把 `LANDebug.Text` 設回 `网络调试`。
  - `RunLABADB` 順序：
    1. `adb -s <serial> shell ip addr show to 0.0.0.0/0 scope global | findstr inet`，以 `/` 分割取第一段，去 `inet ` 與空白，得到手機 IP。
    2. `ipconfig | findstr IPv4`（PC IP 結果未被使用）。
    3. `adb tcpip 5555`；若 stdout 含 `restarting`：
       - `adb connect <phone-ip>`（未帶 port，預設 5555）。
       - 若 stdout 含 `connected`：對話框「连接成功！ / 请在列表内选择网络设备，连接后即可断开数据线！」/「确定」，再 `RefreshDevices.PerformClick()`。
       - 否則對話框「连接失败！ / 手机与电脑必须处于同一局域网，请检查网络设置！」/「确定」。
  - `LANDebug` 不要求目前裝置為 USB；只要 `ConnDevice.Text` 含 `:` 或 `tcp` 就當作已連無線。

### 1.3 事件對照

| 控件/事件 | Main.cs 行號 | 行為 / 確認 | 設定 |
|---|---|---|---|
| `MaterialTabControl1.SelectedIndexChanged` | 4936-5036 | 見各分頁；case 0 再檢查連線並跑 `GetDeviceData` | 無 |
| `ConnDevice.SelectedIndexChanged` | 7002-7016 | 見上 | 無 |
| `RefreshDevices.Click` | 7018-7032 | 見上 | 無 |
| `LANDebug.Click` | 6641-6651；`RunLABADB` 6653-6669 | 無線 ADB；成功/失敗對話框；斷開成功可結束程式 | 無 |
| `RebootBtn.Click` | 6226-6233 | 確認「重启?」→ `adb -s <serial> shell reboot` → SnackBar「已重启」 | 無 |
| `FBBtn.Click` | 6235-6242 | 確認「进入Fastboot模式?」→ `adb -s <serial> reboot bootloader` →「已重启并进入Fastboot模式」 | 無 |
| `RecBtn.Click` | 6244-6251 | 確認「进入Recovery模式?」→ `adb -s <serial> reboot recovery` →「已重启并进入Recovery模式」 | 無 |
| `FBDBtn.Click` | 6920-6927 | 確認「进入Fastbootd模式? 该功能仅对动态分区机型生效！」→ `adb -s <serial> reboot fastboot` →「已重启并进入Fastbootd模式」 | 無 |
| `DownBtn.Click` | 7034-7041 | 確認「进入9008串口模式(非所有机型支持，请勿反馈)」→ `adb -s <serial> reboot edl` →「已重启并进入EDL模式」 | 無 |
| `PowerBtn.Click` | 6261-6268 | 確認「关机?」→ `adb -s <serial> reboot -p` →「已关机」 | 無 |
| `cpu0Data…cpu11Data.Click` | 6812-6870 | 呼叫 `ShowFreqTable(n)`；`cpu0Data` 另有空處理 `cpu0Data_Click_1`（6916-6918） | 無 |
| `TimerDiag.Tick` | 6702-6716 | 每秒 `n++`；`n==10` 首次免責/導流提示 | `showAlwaysFreeDiag` R/W |
| `CpuFresher`（執行緒） | 6718-6746 | 永久輪詢 CPU 頻率；無 UI 事件 | 讀 `freshCpuSpeed`（間接） |
| `Main_Load` | 4699-4774 | 啟動初始化；檢查檔案/連線/主題；啟動 CPU 執行緒 | 讀 `StartPageIndex`、`DThemeNum`、`freshCpuSpeed`；寫 `miSafeDebug` |
| `Main_Load2` | 4930-4934 | 每次 Activated 重設視窗大小 | 無 |
| `MaterialButton5` | 無事件 | 死按鈕 | 無 |

### 1.4 Rust 版對照

| 功能 | 狀態 | 說明 |
|---|---|---|
| 品牌、型號、Android/API、ABI、SoC、解析度、密度、序號、建置編號、Fingerprint、電池摘要 | Rust 版目前有 | `ui_overview`（`src/ui.rs:1032-1160`）顯示；Rust 的 SoC/序號來源鍵與原版不同，屬解析策略差異 |
| 主板 ID、`ro.product.odm.name`、`/proc/cpuinfo Hardware` fallback、內核版本、`/proc/uptime` 開機時間、UFS/eMMC 判斷 | Rust 版缺 | 原版在 `GetDeviceData` 逐項查詢，Rust `DeviceOverview` 無欄位 |
| CPU 頻率與可用頻率表 | Rust 版行為不同 | Rust 按鈕按需讀取且上限 63 核、不常駐；原版永久 900 ms 輪詢、最多 12 核、可用頻率表漏最後一項 |
| 快速重啟：系統 / Bootloader / Recovery / EDL / 關機 | Rust 版目前有 | Rust 也有二次確認（`ui_overview`、`ask_reboot`） |
| Fastbootd 快速重啟 | Rust 版缺 | 原版 `reboot fastboot`；Rust 無此按鈕 |
| 無線 ADB（`adb tcpip 5555` / `adb connect <手機IP>` / 斷開） | Rust 版缺 | Rust 只能操作已出現在 `adb devices` 的裝置 |
| 全狀態裝置下拉 | Rust 版行為不同 | 原版把 `adb devices` 所有列都填入，即使 offline/unauthorized；Rust 只列 `state=="device"`（`src/ui.rs:869-882`） |
| 首次 MIUI 注意事項、永久免費提示、啟動時檢查 4 個 adb 元件 | Rust 版缺 | 原版有狀態旗標與外部網址開啟；Rust 改為 adb 路徑偵測 |
| 死按鈕 `MaterialButton5` / `ComboBox1` | Rust 版缺 | 不具使用者功能，復刻時可刻意不重現 |

---

## 2. TabPage2 — 软件管理（SelectedIndex 1）

### 2.1 UI 控件

| 控件 | 類型 | 資源文字 / Hint | 備註 |
|---|---|---|---|
| `TabPage2` | TabPage | `软件管理` | 進入時啟動 `ReadAct` 執行緒 |
| `MaterialLabel3` | MaterialLabel | `软件管理` | 區塊標題 |
| `MaterialLabel4` | MaterialLabel | `安装APK/推送文件` | 安裝/推送區標題 |
| `MaterialLabel5` | MaterialLabel | `Google套件管理` | Google 批次區標題 |
| `AutoFillPkg` | MaterialSwitch | `自动填充` | 啟用後每秒跟隨前景套件 |
| `pkg` | MaterialTextBox2 | Hint `软件包名` | 所有單一套件操作的來源 |
| `pkg2` | MaterialTextBox2 | Hint `当前界面包名` | 每秒更新；不可由使用者決定值 |
| `act` | MaterialTextBox2 | Hint `当前界面活动` | 每秒更新 |
| `InsPkg` | MaterialButton | `安装软件` | 開啟多選 APK 檔案對話框 |
| `SedFile` | MaterialButton | `发送文件` | 開啟多選檔案對話框 |
| `OpenApk` | MaterialButton | `运行` | `monkey` 啟動 |
| `FCApk` | MaterialButton | `强制停止` | `am force-stop` |
| `EnablePkg` | MaterialButton | `启用` | `pm enable` |
| `BanPkg` | MaterialButton | `禁用` | `pm disable-user` |
| `MaterialButton1` | MaterialButton | `禁用` | **死按鈕，未綁事件；與 BanPkg 重複** |
| `WipeApk` | MaterialButton | `清除数据` | `pm clear` |
| `KeepDataApk` | MaterialButton | `保留数据卸载` | `pm uninstall -k` |
| `UniApk` | MaterialButton | `卸载` | 分流第三方/系統 |
| `InfoApk` | MaterialButton | `软件信息` | 版本欄位長文字框 |
| `ExtApk` | MaterialButton | `提取安装包` | `pm path` + `pull` |
| `PhbUniApk` | MaterialButton | `卸载锁设置` | API 25–35 的 package service call |
| `LogInfo` | MaterialButton | `操作记录` | 開 `Log\history.txt` |
| `ChooseAll` | MaterialSwitch | `全选` | 控制以下 18 個 checkbox |
| `bt` | MaterialCheckbox | `备份` | Google 套件 |
| `one` | MaterialCheckbox | `One` | Google 套件 |
| `pay` | MaterialCheckbox | `Pay` | Google 套件 |
| `ytb` | MaterialCheckbox | `Youtube` | 實際停用套件為 YouTube Music |
| `dy` | MaterialCheckbox | `电影` | Google 套件 |
| `dri` | MaterialCheckbox | `云盘` | Google 套件 |
| `duo` | MaterialCheckbox | `Duo` | Google 套件 |
| `gb` | MaterialCheckbox | `键盘` | Google 套件 |
| `chm` | MaterialCheckbox | `Chrome` | Google 套件 |
| `yy` | MaterialCheckbox | `音乐` | Google 套件 |
| `map` | MaterialCheckbox | `地图` | Google 套件 |
| `xc` | MaterialCheckbox | `相册` | Google 套件 |
| `sousuo` | MaterialCheckbox | `搜索` | Google 套件 |
| `gsf` | MaterialCheckbox | `框架` | Google 套件 |
| `bk` | MaterialCheckbox | `播客` | Google 套件 |
| `yx` | MaterialCheckbox | `邮箱` | Google 套件 |
| `gms` | MaterialCheckbox | `服务` | Google 套件 |
| `store` | MaterialCheckbox | `商店` | Google 套件 |
| `EnableAll` | MaterialButton | `启用所选` | 依照已勾選項目逐條 `pm enable` |
| `DisableAll` | MaterialButton | `禁用所选` | 依照已勾選項目逐條 `pm disable-user` |

非視覺元件：`OpenFileDialog1`（標題/篩選器由 `InsPkg_Click`、`SedFile_Click` 動態設定，`Multiselect=true`，供安裝 APK 與推送檔案共用）。

### 2.2 進入分頁、前景套件輪詢與共用手法

#### 進入分頁（`TabControl1_SelectedIndexChanged` case 1，`4946-4959`）

- `runCmd.CheckConnection`。
- `new Thread(ReadAct).Start()`。
- 讀 `autoFill`：true→`AutoFillPkg.Checked=true`、`pkg.Enabled=false`；false→`AutoFillPkg.Checked=false`、`pkg.Enabled=true`。
- `AutoFillPkg_CheckedChanged`（`6460-6477`）：
  - Checked：`autoFill=true`、`pkg.Enabled=false`、`pkg.Hint="软件包名(关闭自动填充可手动输入)"`，Save。
  - Unchecked：`autoFill=false`、`pkg.Enabled=true`、`pkg.Hint="软件包名"`、`pkg.Text=""`，Save。

#### `ReadAct`（`5098-5119`）

迴圈直到該分頁不再被選中：

```text
每 1000 ms：
  pkg2.Text = runCmd.GetPkg(true,  serial)   // adb shell dumpsys window | findstr mCurrentFocus → 套件名
  act.Text  = runCmd.GetPkg(false, serial)   // 同上 → Activity 名
  if AutoFillPkg.Checked: pkg.Text = pkg2.Text
```

`GetPkg` 的解析與失敗文字 `"获取中..."` 見 §0.3。`ReadAct` 只在離開分頁後多做一輪後停止；重新進入會再起新執行緒。

#### `GetApkExist(pkgName)`（`5224-5232`）

- 執行 `adb -s <serial> shell pm path <pkgName>`，移除 `package:` 與 `\r\n` 後非空→存在。
- 大部分單一套件操作在動作前都先呼叫此函式；失敗時對話框「ERROR / <pkg>不存在，请检查包名！」/「确定」。

#### `AutoFillPkg` 與手動輸入的關係

- 自動填充開啟時 `pkg` 每秒被前景套件覆蓋，且輸入框停用；若要操作系統設定以外的套件，必須先關閉「自动填充」。
- 關閉時會清空 `pkg`。`pkg2`/`act` 仍每秒更新，但不再填入 `pkg`。

### 2.3 單一套件操作（含前置、確認與命令）

所有命令加上 `adb -s <serial>` 前綴，以下用 `<adb>` 代表。操作記錄寫入 `Log\history.txt`（相對程式工作目錄），格式為 `WriteLog(op, pkg)`，並在開頭加換行。`Log` 目錄若不存在，`File.AppendAllText` 會拋例外（原版未處理）。

| 控件 / 事件 | Main.cs 行號 | 前置檢查 | 確認對話框 | 實際命令 / 結果 |
|---|---|---|---|---|
| `EnablePkg.Click` → `MaterialButton2_Click` | 5234-5244 | `GetApkExist`，失敗 ERROR | 無 | `adb -s <serial> shell pm enable <pkg>`；SnackBar「已启用 <pkg>」；記錄 `启用      ` |
| `BanPkg.Click` | 5352-5370 | `GetApkExist`，失敗 ERROR | 「二次确认 / 禁用 <pkg> ?」/「确定」/「取消」 | 確認後 `adb -s <serial> shell pm disable-user <pkg>`；stdout 含 `disabled`→SnackBar「已禁用 <pkg>」+記錄 `禁用      `；否則「禁用失败！ / 系统不允许禁用本软件，这是无解的！」 |
| `WipeApk.Click` | 5372-5384 | `GetApkExist`，失敗 ERROR | 「二次确认 / 确定要清除<pkg>的全部数据吗？」 | `adb -s <serial> shell pm clear <pkg>`；**不看結果**，直接 SnackBar「已清除 <pkg> 数据」+記錄 `清除数据` |
| `KeepDataApk.Click` | 5386-5404 | `GetApkExist`，失敗 ERROR | 「二次确认 / 保留数据卸载 <pkg> ?」 | `adb -s <serial> shell pm uninstall -k <pkg>`；含 `Success`→SnackBar「已保留数据卸载 <pkg>」+記錄 `卸载(保留数据)`；否則 ERROR「卸载 <pkg>失败。不支持卸载系统软件！」 |
| `OpenApk.Click` | 5444-5454 | `GetApkExist`，失敗 ERROR | 無 | `adb -s <serial> shell monkey -p <pkg> -c android.intent.category.LAUNCHER 1 `（尾端有空白）；SnackBar「已启动 <pkg>」+記錄 `运行      ` |
| `FCApk.Click` | 5456-5466 | `GetApkExist`，失敗 ERROR | 無 | `adb -s <serial> shell am force-stop <pkg>`；SnackBar「已停止 <pkg>」+記錄 `强制停止` |
| `ExtApk.Click`，執行緒 `ExtApkThread` | 5468-5478、5480-5514 | `GetApkExist`，失敗 ERROR；按鈕先改「提取中...」 | 成功：「完成 / 已保存 <pkg>_<versionName>.apk 到ApkExt目录。」/「确定」/「打开目录」；失敗：「提取失败 / 请查看日志」/「查看日志」/「关闭」 | 見 §2.4 |
| `ExtApk2` MouseWheel（**重載後為空方法**） | 6766-6768（空的 MouseEventArgs 重載）；5516-5522（EventArgs 重載，未接線） | 無 | 若可執行則是「完成 / 已重新安装系统软件 <pkg>」 | 原意：`adb -s <serial> shell cmd package install-existing <pkg>`，stdout 含 `installed for user` 才提示。**實際 MouseWheel 綁到 `(object, MouseEventArgs)` 空重載（6766-6768），所以原版 UI 無法觸發** |
| `InfoApk.Click` | 5524-5540 | `GetApkExist`，失敗 ERROR | 無 | 開 `LongMsgBox`；讀 `dumpsys package <pkg> \| findstr "version"` 與 `\| findstr "primaryCpuAbi"`，取 versionCode/minSdk/targetSdk/versionName/ABI 拼成多行文字（實作脆弱，見下） |
| `UniApk.Click` | 5406-5442 | 見下方分流 | 第三次分流有多重警告 | 見 §2.5 |
| `PhbUniApk.Click` | 6523-6620 | 見 §2.6 | 見 §2.6 | 見 §2.6 |
| `LogInfo.Click` → `MaterialButton11_Click` | 6505-6517 | 無 | 開啟失敗才顯示「提示 / 没有任何操作记录！」 | `Process.Start("Log\\history.txt")` |

`InfoApk_Click` 的欄位拼接（`5534-5539`）：

- `array = Split(findstr "version" 的 stdout, "signatures=")[0]`。
- `array2 = Split(Mid(array[0], 4), " ")`；`array3 = Split(array[0], "\r\n")`。
- ABI：`dumpsys package <pkg> | findstr "primaryCpuAbi"` 去掉所有空白與所有 CRLF。
- 最後文字約為：`versionName` + 換行 + `array2[1]` + 換行 + `array2[2]` + 換行 + `array2[3]` + ABI。原版本質上是把 `versionCode/ minSdk/ targetSdk/ versionName` 的原始欄位列出；不同 Android 版本欄位格式變動時可能拋例外。

### 2.4 提取 APK（`ExtApkThread`）

1. `adb -s <serial> shell pm path <pkg>` → 去 `package:`、CRLF，得手機上的 base APK 路徑。
2. `adb -s <serial> shell dumpsys package <pkg> | findstr "versionName="`，以 `=` 分割取第 2 段並清 CRLF，得版本。
3. 目標：`Application.StartupPath + "\ApkExt\" + pkg + "_" + versionName + ".apk"`。
4. `adb -s <serial> pull "<apkPath>" "<destPath>"`。
5. 若回傳不含 `failed`：
   - 通知成功，顯示檔名 `pkg_versionName.apk`、目錄 `ApkExt`；按「打开目录」→ `Process.Start(absPath)`。
6. 否則把 pull stdout 寫入 `exe\Log\file.txt`；按「查看日志」→ `Process.Start(logPath)`。
7. 按鈕還原為「提取安装包」。

### 2.5 完整解除安裝分流（`UniApk_Click`，5406-5442）

1. 先執行 `adb -s <serial> shell pm list package -3`，以 `Contains(pkg.Text)`（子字串，不是整行比對）判斷。
2. **第三方路徑**：
   - 確認「二次确认 / 卸载 <pkg> ?」。
   - 命令：`adb -s <serial> uninstall <pkg>`。
   - 只有 stdout 含 `Success` 才 SnackBar「已卸载 <pkg>」+ 記錄 `卸载      `；失敗沒有額外錯誤對話框。
3. **非第三方路徑**：
   - 先問「二次确认 / 卸载 <pkg> ?」；取消則結束。
   - 再以 `shell pm list package -s` 的 `Contains(pkg)` 判斷系統套件。
   - 不是系統套件→ERROR「<pkg> 不存在！」。
   - 是系統套件→依序三個對話框，全部要通過：
     1. 「检测到 <pkg> 为系统软件！ / 卸载系统软件可能导致无法开机！建议使用[禁用]功能，效果相同。」主按鈕「坚持卸载」，取消按鈕（預設不繼續）。
     2. 「警告！ / 若无法开机，您可能需要清除手机全部数据，且懂得如何刷机救砖！」主按鈕「我是老手，已备份数据且有丰富的玩机救砖经验」，取消按鈕。
     3. 「最后一次警告！ / 继续则代表您同意承担全部责任，一切后果与作者和软件无关！」主按鈕「取消」，次按鈕「同意，一切后果由我个人承担」；原碼要求回傳 `"Cancel"`，即必須按**次按鈕**才會繼續。
   - 命令：`adb -s <serial> shell pm uninstall -k --user 0 <pkg>`。
   - 含 `Success`→SnackBar「已卸载系统软件 <pkg>」+ 記錄 `卸载(系统软件)`；否則 ERROR「卸载 <pkg> 失败。厂商不允许卸载该软件！」。
4. 注意 `-k`：系統套件路徑保留資料；第三方路徑用 `adb uninstall`，沒有 `--user 0`。

### 2.6 卸載鎖設定（`PhbUniApk_Click`，6523-6620）

前置：

1. `GetApkExist(pkg)` 必須為真。
2. `shell pm list package -3` 必須包含 `pkg`，否則「ERROR / 本功能仅适用于第三方软件！」。
3. 讀 `getprop ro.build.version.sdk`：
   - `<25` →「ERROR / 本功能不支持安卓7.1.2以下的系统」（`知道了`）並返回。
   - `>35` →「ERROR / 本功能不支持安卓15以上的系统」並返回。
   - API→`num` 對照：

| API | num |
|---:|---:|
| 25 | 145 |
| 26 | 151 |
| 27 | 151 |
| 28 | 152 |
| 29 | 151 |
| 30 | 156 |
| 31 | 136 |
| 32 | 136 |
| 33 | 133 |
| 34 | 134 |
| 35 | 138 |

4. 查詢狀態：`adb -s <serial> shell service call package <num+1> s16 <pkg> i32 0`。
   - 若 stdout 含 `1` → 目前「已被禁止卸载，是否允许？」；對話框「状态 / <pkg> 已被禁止卸载，是否允许？」主按鈕「允许」：
     - 按允許→`shell service call package <num>  s16  <pkg> i32 0 i32 0`→SnackBar「已允许卸载 <pkg>」。
   - 否則→「当前可卸载，是否禁止卸载？」；對話框「状态 / <pkg> 当前可卸载，是否禁止卸载？」主按鈕「禁止」：
     - 按禁止→`shell service call package <num>  s16  <pkg> i32 1 i32 0`。
     - 再查 `<num+1>`；stdout 含 `1`→SnackBar「已禁止卸载 <pkg>」，否則 SnackBar「当前系统不允许此操作，本功能不可用！<pkg>」。
   - `service call` 命令中的雙空格為原碼照抄，可保留。

### 2.7 安裝 APK 與推送檔案

#### 安裝 APK（`InsPkg_Click` 5246-5262；`InstallApk` 5264-5298）

- 檔案對話框：Title「选择APK」、Filter「Android安装包 | *.apk」、`Multiselect=true`、`RestoreDirectory=false`。取消後按鈕還原「安装软件」。
- 開始時把按鈕文字改「安装中...」，開新執行緒；先把 `exe\Log\file.txt` 清空。
- 對每個選取檔案：
  - `allowDowngrade == false`：
    ```text
    adb -s <serial> install <over14> "<apk>" 2>>"<exe>\Log\file.txt"
    ```
  - `allowDowngrade == true`：
    ```text
    adb -s <serial> install <over14> -r -d "<apk>" 2>>"<exe>\Log\file.txt"
    ```
  - `<over14>`：SDK > 33 時為 `" --bypass-low-target-sdk-block "`，否則為空白。
  - stdout 含 `Success` 計成功，否則計失敗；stderr 只寫入 log 檔，不清空 stdout 的原始紀錄（只清檔後追加 stderr）。
- 結果：
  - 全部成功：對話框「本次安装 <總數> 个软件 / 成功 <成功> 个，失败 0 个」。
  - 有失敗：同標題、同內容，按鈕「确定」/「查看日志」；按「查看日志」→ `Process.Start(exe\Log\file.txt)`。
- 結束還原按鈕文字「安装软件」。
- 注意：沒有逐檔確認、沒有「重新安裝」以外的 `-r` 行為；`allowDowngrade=false` 時連 `-r` 都不加，這是原版現況。

#### 推送檔案（`SedFile_Click` 5300-5315；`SendFile` 5317-5350）

- 檔案對話框：Title「选择文件」、Filter「所有文件| *.*」、多選。
- 開始按鈕改「发送中...」，清空 `exe\Log\file.txt`。
- 對每個選取檔案：
  - 取本地檔名（以 `\` 分割最後一段）。
  - 命令：`adb -s <serial> push "<localPath>" "<pushFilePath><filename>"`。
  - `<pushFilePath>` 來自設定，預設 `/sdcard/`；不驗證是否以 `/` 結尾。
  - stdout 含 `pushed` 計成功；否則計失敗並把 stdout 追加到 log。
- 結果同安裝：全部成功顯示數量；有失敗提供「查看日志」。
- 按鈕還原「发送文件」。

### 2.8 Google 套件批次操作

`ChooseAll_CheckedChanged`（5542-5586）把 18 個 checkbox 全部設為 true/false。

`EnableAll` → `MaterialButton10_Click`（5588-5663）依下列對照逐條執行 `adb -s <serial> shell pm enable <package>`；`DisableAll_Click`（5665-5740）逐條執行 `adb -s <serial> shell pm disable-user <package>`。兩者最後只顯示 SnackBar「已启用所选项」/「已禁用所选项」，**不看個別結果、不確認、不記錄**。

| Checkbox | 文字 | 套件 |
|---|---|---|
| `gsf` | 框架 | `com.google.android.gsf` |
| `gms` | 服务 | `com.google.android.gms` |
| `bt` | 备份 | `com.google.android.backuptransport` |
| `bk` | 播客 | `com.google.android.apps.podcasts` |
| `one` | One | `com.google.android.apps.subscriptions.red` |
| `pay` | Pay | `com.google.android.apps.walletnfcrel` |
| `ytb` | Youtube | `com.google.android.apps.youtube.music` |
| `chm` | Chrome | `com.android.chrome` |
| `gb` | 键盘 | `com.google.android.inputmethod.latin` |
| `store` | 商店 | `com.android.vending` |
| `yy` | 音乐 | `com.google.android.music` |
| `dy` | 电影 | `com.google.android.videos` |
| `dri` | 云盘 | `com.google.android.apps.docs` |
| `duo` | Duo | `com.google.android.apps.tachyon` |
| `map` | 地图 | `com.google.android.apps.maps` |
| `xc` | 相册 | `com.google.android.apps.photos` |
| `sousuo` | 搜索 | `com.google.android.googlequicksearchbox` |
| `yx` | 邮箱 | `com.google.android.gm` |

### 2.9 操作記錄格式

`Log\history.txt` 每次以 `File.AppendAllText` 追加：

```text
\r\nYYYY-MM-DD_HH:mm:ss     <op>     <pkg>
```

`<op>` 原碼包含尾端對齊空白（例如 `启用      `、`禁用      `、`卸载      `、`运行      `、`卸载(保留数据)`、`卸载(系统软件)`、`强制停止`、`清除数据`）。`LogInfo` 只開檔，不清空；檔案不存在時拋例外，顯示「没有任何操作记录！」。

### 2.10 事件對照補充

| 事件 | 行號 | 行為 |
|---|---|---|
| `AutoFillPkg.CheckedChanged` | 6460-6477 | 見 §2.2 |
| `ChooseAll.CheckedChanged` | 5542-5586 | 見 §2.8 |
| `EnableAll.Click` | 5588-5663 | 見 §2.8 |
| `DisableAll.Click` | 5665-5740 | 見 §2.8 |
| `ReadAct`（執行緒） | 5098-5119 | 每秒讀前景套件/Activity；可自動覆蓋 `pkg` |
| `GetApkExist` | 5224-5232 | 套件存在檢查 |
| `InsPkg` / `InstallApk` | 5246-5262 / 5264-5298 | 多檔安裝、選項與結果 |
| `SedFile` / `SendFile` | 5300-5315 / 5317-5350 | 多檔推送 |
| `PhbUniApk` | 6523-6620 | 卸載鎖 service call |

### 2.11 Rust 版對照

| 功能 | 狀態 | 說明 |
|---|---|---|
| 套件清單（全部／第三方／系統／已停用）、搜尋、選擇、套件操作 | Rust 版目前有 | 原版沒有清單，只靠手動/自動 `pkg`；Rust 新增清單，不是原版 UI |
| 啟動、強制停止、啟用、停用、清除資料、安裝 APK、提取 APK | Rust 版目前有 | 個別命令大致一致；Rust 停用為 `pm disable-user --user 0`，原版為 `pm disable-user` |
| 停用、清除資料、卸載的二次確認 | Rust 版目前有 | Rust 確認文案不同；Rust 清除資料確認較完整 |
| 單一操作鎖定與進度 | Rust 版目前有 | 原版以執行緒直接操作，無全域 busy lock |
| Google 套件 18 項批次啟用/停用、全選 | Rust 版缺 | 原版 `pm enable` / `pm disable-user` 逐項，無確認 |
| 前景套件/Activity 每秒讀取、自動填充 | Rust 版缺 | 原版 `dumpsys window \| findstr mCurrentFocus` 每秒 2 次 |
| 安裝多選 APK、`allowDowngrade` 的 `-r -d`、SDK>33 的 `--bypass-low-target-sdk-block` | Rust 版缺 | Rust 只有單一路徑輸入，固定 `install -r`，無降級選項與多檔摘要/log |
| 發送檔案到手機、手機路徑設定、逐檔結果 | Rust 版缺 | 原版 `adb push` 與 `pushFilePath` |
| 操作歷史 `Log\history.txt` 與查看 | Rust 版缺 | 原版所有主要套件動作會寫入 |
| 保留資料卸載 `pm uninstall -k` | Rust 版缺 | Rust 只有目前使用者與完全卸載 |
| 系統套件三警告卸載流程 | Rust 版缺 | Rust 的「目前使用者」不分系統/第三方，也沒有三警告 |
| 卸載鎖設定 `PhbUniApk` | Rust 版缺 | 需 API 25–35 與 transaction code 映射 |
| 軟體資訊（版本、SDK、ABI） | Rust 版缺 | Rust 清單只顯示套件名 |
| APK 提取帶 versionName、輸出到 `ApkExt`、完成開目錄 | Rust 版行為不同 | Rust 輸出 `exports\<pkg>.apk`，不取 versionName |
| 自動還原系統套件 `install-existing` | Rust 版缺 | 原版為未接線的死碼（MouseWheel 空重載），非可觸達功能 |
| `AutoFillPkg` 設定項與 `pkg2`/`act` 顯示 | Rust 版缺 | Rust 無此設定 |
| 原版死按鈕 `MaterialButton1` | Rust 版缺 | 不具功能 |

---

## 3. TabPage4 — 显示控制（SelectedIndex 2）

### 3.1 UI 控件

| 控件 | 類型 | 資源文字 / Hint / 選項 | 備註 |
|---|---|---|---|
| `TabPage4` | TabPage | `显示控制` | 進入時啟動 `GetDens`、`GetReso` |
| `MaterialLabel6` | MaterialLabel | `屏幕分辨率` | |
| `MaterialLabel7` | MaterialLabel | `显示密度` | |
| `MaterialLabel8` | MaterialLabel | `按键模拟` | |
| `MaterialLabel9` | MaterialLabel | `*右键点击【锁屏】可弹出关机菜单（部分设备无效，请自行尝试）` | |
| `MaterialLabel10` | MaterialLabel | `*右键点击【截屏】可打开存放截屏的文件夹` | |
| `DensNow` | MaterialLabel | 初始 `Loading...` | 顯示 DPI + 最小寬度 dp |
| `ResoNow` | MaterialLabel | 初始 `Loading...` | 顯示目前解析度 |
| `ResoX` | MaterialTextBox2 | Hint `横向像素` | |
| `ResoY` | MaterialTextBox2 | Hint `纵向像素` | |
| `DensType` | MaterialComboBox | Hint `单位`；選項 `DPI`、`dp` | 切換只改 `DensNum.Hint` |
| `DensNum` | MaterialTextBox2 | 初始 Hint `DPI` | 切換單位後 Hint 變成 `DPI` 或 `dp` |
| `ChangeDens` | MaterialButton | `修改` | 套用密度 |
| `RestoreDens` | MaterialButton | `恢复` | `wm density reset` |
| `ChangeReso` | MaterialButton | `修改` | 套用解析度 |
| `RestoreReso` | MaterialButton | `恢复` | `wm size reset` |
| `MaterialComboBox1` | MaterialComboBox | Hint `单位`；選項 `DPI`、`dp` | **未綁事件、未被讀取；重複死控件** |
| `Label54` | Label | 無文字（Visible=False） | 隱藏 |
| `HomeBtn` | MaterialButton | `主页` | keyevent 3 |
| `BackBtn` | MaterialButton | `返回` | keyevent 4 |
| `MulBtn` | MaterialButton | `多任务` | keyevent 187 |
| `LSBtn` | MaterialButton | `锁屏` | keyevent 26 / 長按電源選單 |
| `MuteBtn` | MaterialButton | `静音` | keyevent 164 |
| `VolPBtn` | MaterialButton | `音量+` | keyevent 24 |
| `VolMBtn` | MaterialButton | `音量-` | keyevent 25 |
| `SCBtn` | MaterialButton | `截屏` | 手機儲存 + 可選 pull/刪除 |

### 3.2 進入分頁與顯示值計算

#### 進入分頁（case 2，`4960-4970`）

- `runCmd.CheckConnection`。
- 同時各起一條執行緒：`GetDens()`、`GetReso()`；兩者都各自呼叫 `wm density` / `wm size`，`GetDens` 還會呼叫 `GetReso` 取得目前寬度，因此會有多條重複命令。

#### 解析與計算

- `GetReso()`（`5186-5212`）：
  - `adb -s <serial> shell wm size`
  - 若有 `Override size:` → 取冒號後到 CRLF 前，顯示 `分辨率：<WxH>`，回傳**橫向寬度 W**（`Split("x")[0]`）。
  - 否則去 `Physical size: `，顯示 `分辨率：<WxH>`，回傳 W。
  - 失敗→`分辨率：N/A`，回傳 0。
- `GetDens()`（`5160-5184`）：
  - `adb -s <serial> shell wm density`
  - 若有 `Override density:` → 取數字；否則去 `Physical density: `。
  - 顯示：`显示密度(DPI)：<dpi>   最小宽度(dp)：<GetDensDP(dpi, GetReso())>`。
  - 失敗→`显示密度：N/A`，回傳 0。
- `GetDensDP(dpi, width)`（`5214-5217`）：`round(width * 160 / dpi)`。
- `GetDensDPI(dp, width)`（`5219-5222`）：`round(width * 160 / dp)`。
- 由此可知 `DensNum` 單位為 `dp` 時，原版是把換算出來的 **DPI 整數**送去 `wm density`，不是直接送 dp。
- `DensType_SelectedIndexChanged`（`5777-5780`）：只把 `DensNum.Hint` 設為選單字串（ASCII `DPI` 或 `dp`），不重算、不更新欄位。

### 3.3 事件與命令

| 控件 / 事件 | Main.cs 行號 | 實際命令 / 行為 | 確認 / SnackBar |
|---|---|---|---|
| `ChangeDens.Click` → `MaterialButton4_Click` | 5742-5757 | `DensType.SelectedItem == "DPI"`：`adb -s <serial> shell wm density <DensNum.Text>`；否則 `... wm density <round(width*160/DensNum.Text)>`。完成後另起執行緒 `GetDens()` | 無確認；SnackBar「修改完成！」 |
| `ChangeReso.Click` | 5759-5763 | `adb -s <serial> shell wm size <ResoX.Text>x<ResoY.Text>` | 無確認、**不重新讀取**；SnackBar「修改完成！」 |
| `RestoreDens.Click` | 5765-5769 | `adb -s <serial> shell wm density reset` | 無確認；SnackBar「已恢复默认」 |
| `RestoreReso.Click` | 5771-5775 | `adb -s <serial> shell wm size reset` | 無確認；SnackBar「已恢复默认」 |
| `HomeBtn.Click` | 6145-6149 | `adb -s <serial> shell input keyevent 3` | SnackBar「主页键」，500 ms |
| `BackBtn.Click` | 6157-6161 | `adb -s <serial> shell input keyevent 4` | SnackBar「返回键」，500 ms |
| `MulBtn.Click` | 6151-6155 | `adb -s <serial> shell input keyevent 187` | SnackBar「多任务键」，500 ms |
| `LSBtn.MouseUp` → `LSBtn_Clic1k` | 6163-6176 | **左鍵**：`adb -s <serial> shell input keyevent 26`；**右鍵**：`adb -s <serial> shell input keyevent --longpress KEYCODE_POWER`（`InputLongKeyevent`） | SnackBar「电源键」/「关机菜单」，500 ms |
| `MuteBtn.Click` | 6182-6186 | `adb -s <serial> shell input keyevent 164` | SnackBar「静音」，500 ms |
| `VolPBtn.Click` | 6188-6192 | `adb -s <serial> shell input keyevent 24` | SnackBar「音量+」，500 ms |
| `VolMBtn.Click` | 6194-6198 | `adb -s <serial> shell input keyevent 25` | SnackBar「音量-」，500 ms |
| `SCBtn.MouseUp` → `SCBtn_Click` | 6200-6224 | 見 §3.4 | SnackBar；右鍵開資料夾 |
| `MaterialComboBox1` | 無事件 | 死控件 | 無 |

`LSBtn` 另外有 `Click` → `LSBtn_Click`（`6178-6180`）空處理；實際操作在 MouseUp。`BackBtn` 另有 `BackBtn_Click_1`（`6694-6696`）空處理。`MaterialButton4`（TabPage5 上的獨立按鈕）沒有事件；本頁叫 `ChangeDens`。

### 3.4 截屏（`SCBtn_Click`，6200-6224）

左鍵 MouseUp：

1. 時間字串 `DateTime.Now.ToString("yyyy-MM-dd_HH-mm-ss")`。
2. `adb -s <serial> shell /system/bin/screencap -p /sdcard/<time>.png`。
3. SnackBar「已保存 <time>.png 在手机存储」。
4. 若設定 `PushToPc == true`：
   - `adb -s <serial> pull /sdcard/<time>.png "<exeDir>\Screenshots"`；SnackBar「已推送 <time>.png 到Screenshots目录」。
5. 若設定 `PushToPcDel == true`：
   - `adb -s <serial> shell rm /sdcard/<time>.png`。
6. 不做確認、不做結果檢查；目錄需存在（原版未 create）。

右鍵 MouseUp：

- `Process.Start("Screenshots")`（相對路徑；依程式工作目錄）。

### 3.5 Rust 版對照

| 功能 | 狀態 | 說明 |
|---|---|---|
| 讀取/套用解析度 `wm size` 與重置 | Rust 版目前有 | Rust 單一輸入 `WxH`，有格式驗證與二次確認；原版 X/Y 分欄、無驗證、無確認 |
| 讀取/套用密度 DPI 與重置 | Rust 版目前有 | Rust 只有 DPI，無 dp 單位；Rust 有確認，原版無 |
| 密度 `dp` 單位、依寬度換算 DPI、顯示最小寬度 dp | Rust 版缺 | 原版 `round(width*160/dp)` |
| 顯示目前密度與字體縮放、動畫、逾時 | Rust 版目前有 | 原版顯示密度/解析度在本頁，字體/動畫/逾時在 TabPage5；Rust 合併在「顯示與系統」；原版本頁只讀 DPI/解析度 |
| 原生按鍵模擬（首頁/返回/多任務/音量/靜音/鎖屏/長按電源） | Rust 版行為不同 | Rust 把按鍵移到「腳本與模擬」；有首頁/返回/最近任務/電源/音量/靜音/Enter，但無長按電源、無鎖屏右鍵；靜音用 keycode 91，原版用 164 |
| 截屏 | Rust 版行為不同 | 原版手機端 `screencap` + 可選 pull/刪除，右鍵開資料夾；Rust 新分頁 `exec-out screencap -p`、自訂路徑、預覽，無手機端檔案與右鍵 |
| 套用/重置的二次確認 | Rust 版行為不同 | Rust 有確認；原版四個顯示按鈕都無確認 |
| 原版「檢查設備」與 `GetDens`/`GetReso` 失敗處理 | Rust 版行為不同 | Rust 失敗會鎖定表單避免誤寫；原版顯示 N/A 後仍可按修改 |
| 原版隱藏 `Label54`、死 `MaterialComboBox1` | Rust 版缺 | 非功能 |

---

## 4. TabPage3 — 系统界面（SelectedIndex 3）

### 4.1 UI 控件

| 控件 | 類型 | 資源文字 / Hint / 選項 | 備註 |
|---|---|---|---|
| `TabPage3` | TabPage | `系统界面` | 進入時只檢查連線與 Android 版本警告 |
| `MaterialLabel11` | MaterialLabel | `状态栏图标设置` | 區段標題 |
| `MaterialLabel12` | MaterialLabel | `双栏自动沉浸` | 原版殘留/未綁定文字，不影響行為 |
| `MaterialLabel13` | MaterialLabel | `隐藏状态栏图标` | 狀態欄圖示卡片標題 |
| `CheckButtonROT` | MaterialCheckbox | `左下角旋转提示` | 勾選→`show_rotation_suggestions=0` |
| `StaIconNum2` | MaterialComboBox | Hint `下拉图标个数`；選項 `3,4,5,6,7,8,9,默认` | `StartIndex=0`（3）；選擇即套用 |
| `Killx` | MaterialButton | `去除WiFi的x或！` | 改 captive portal/time zone/ntp |
| `MaterialButton3` | MaterialButton | `沉浸状态栏` | **未綁事件；死按鈕** |
| `IconMargin` | MaterialComboBox | Hint `图标置顶间距`；選項（空白）、`0,5dp,10dp,15dp,20dp,30dp,默认` | `StartIndex=0`（空白）；選擇即套用 |
| `HideStaIco` | MaterialButton | `隐藏` | 批次寫入狀態欄圖示設定 |
| `MaterialCard2` | MaterialCard | 無文字 | 狀態欄圖示勾選卡片 |
| `MaterialLabel14` | MaterialLabel | `勾选表示隐藏、不勾选则显示。点击隐藏统一生效` | Card2 說明 |
| `CheckButtonZEN` | MaterialCheckbox | `声音` | `volume` |
| `CheckButtonBAT` | MaterialCheckbox | `电池` | `battery` |
| `CheckButtonMOBILE` | MaterialCheckbox | `信号` | `mobile` |
| `CheckButtonLOC` | MaterialCheckbox | `定位` | `location` |
| `nfc` | MaterialCheckbox | `NFC` | `nfc` |
| `CheckBox1` | MaterialCheckbox | `显秒` | 寫 `clock_seconds=1/0` |
| `CheckButtonWLAN` | MaterialCheckbox | `无线` | `wifi` |
| `CheckButtonAIR` | MaterialCheckbox | `飞行` | `airplane` |
| `CheckButtonBT` | MaterialCheckbox | `蓝牙` | `bluetooth` |
| `CheckButtonear` | MaterialCheckbox | `耳机` | `headset` |
| `CheckButtoncast` | MaterialCheckbox | `投射` | `cast` |
| `CheckButtonALARM` | MaterialCheckbox | `闹钟` | `alarm_clock` |
| `CheckButtontime` | MaterialCheckbox | `时间` | `clock` |
| `MaterialCard1` | MaterialCard | 無文字 | policy_control 說明與按鈕 |
| `MaterialLabel15` | MaterialLabel | 見下方說明 | policy_control 輸入格式說明 |
| `ExPkg` | MaterialTextBox2 | Hint `排除软件` | **UI 有欄位但事件完全不讀；實際讀取 TabPage2 的 `pkg.Text`** |
| `ReBoth` | MaterialButton | `全部恢复` | `policy_control immersive.full=null` |
| `HideBoth` | MaterialButton | `同时沉浸` | `immersive.full=...` |
| `HideNav` | MaterialButton | `沉浸导航栏` | `immersive.navigation=...` |
| `HideSta` | MaterialButton | `沉浸状态栏` | `immersive.status=...` |

`MaterialLabel15` 原文：

```text
1.全部不沉浸，但在某些软件内沉浸：
填写软件包名，多个包名中间用英文逗号隔开
如：com.android.settings,com.miui.gallery

2.全部沉浸，但在某些软件内不沉浸：
同上，但要在每个软件包名前加减号，开头要加apps
如：apps,-com.android.settings,-com.miui.gallery

*包名可在“软件管理”功能中获取
```

### 4.2 進入分頁與版本警告（case 3，`4971-4988`）

- `runCmd.CheckConnection`。
- 讀 `adb -s <serial> shell getprop ro.build.version.sdk`；若整數 `> 28` 且 `ShowAndroid10 == true`：
  - 對話框「警告 / 检测到你的系统大于Android 10，部分功能可能不受支持，无需反馈！」/「不再提示」。
  - 設 `ShowAndroid10=false` 並 Save。
- 例外被吞掉。
- 不讀取目前狀態欄設定；本頁 checkbox 與 combo 的初始值由開發者設定決定（本頁沒有載入目前 `icon_blacklist` 等值進 UI）。

### 4.3 狀態欄圖示批次設定（`HideStaIco_Click`，5782-5814）

依 checkbox 狀態組成字串（原始順序）：

```text
prefix = "rotate,ime,"
s_volume      = "volume,"      if CheckButtonZEN.Checked else ""
s_battery     = "battery,"     if CheckButtonBAT.Checked else ""
s_nfc         = "nfc,"         if nfc.Checked else ""
s_headset     = "headset,"     if CheckButtonear.Checked else ""
s_cast        = "cast,"        if CheckButtoncast.Checked else ""
s_mobile      = "mobile,"      if CheckButtonMOBILE.Checked else ""
s_clock       = "clock,"       if CheckButtontime.Checked else ""
s_wifi        = "wifi,"        if CheckButtonWLAN.Checked else ""
s_alarm_clock = "alarm_clock," if CheckButtonALARM.Checked else ""
s_airplane    = "airplane,"    if CheckButtonAIR.Checked else ""
s_bluetooth   = "bluetooth,"   if CheckButtonBT.Checked else ""
s_location    = "location,"    if CheckButtonLOC.Checked else ""
value = prefix + s_volume + s_battery + s_clock + s_mobile + s_wifi + s_alarm_clock + s_nfc + s_headset + s_airplane + s_bluetooth + s_location + s_cast
```

實際依序執行三條命令（未檢查結果）：

1. `clock_seconds`：
   - `CheckBox1.Checked=true` → `adb -s <serial> shell settings put secure clock_seconds 1`
   - false → `... settings put secure clock_seconds 0`
2. `show_rotation_suggestions`：
   - `CheckButtonROT.Checked=true` → `... settings put secure show_rotation_suggestions 0`
   - false → `... settings put secure show_rotation_suggestions 1`
3. `icon_blacklist`：
   - `adb -s <serial> shell settings put secure icon_blacklist <value>`
   - 即使全部未勾選，仍會寫下 `rotate,ime,`（尾端逗號）。
4. SnackBar「完成」。

注意：

- 「勾选表示隐藏」；`clock` 對應的是「时间」而不是「显秒」；`CheckBox1` 是「显秒」旗標，與 blacklist 分開。
- `rotate` 與 `ime` 永遠被放進 blacklist，使用者無法在 UI 取消。
- 原版不考慮既有 `icon_blacklist` 的其他 token，每次直接覆蓋。

### 4.4 圖示數量與間距（選擇即套用）

#### `StaIconNum2_SelectedIndexChanged`（`5868-5914`）

- 取 `SelectedItem.ToString()`。
- `"3"`…`"9"` → `adb -s <serial> shell settings put secure sysui_qqs_count <n>`，SnackBar「完成」。
- `"默认"` → `adb -s <serial> shell settings delete secure sysui_qqs_count`，SnackBar「完成」。
- `" "`（空白項）→ 不執行。
- 不讀目前值、無確認、無失敗回報。

#### `IconMargin_SelectedIndexChanged`（`5816-5857`）

- `"0"`、`"5dp"`、`"10dp"`、`"15dp"`、`"20dp"`、`"30dp"` 各自轉成 `0`/`5`/`10`/`15`/`20`/`30`：
  `adb -s <serial> shell settings put secure sysui_rounded_content_padding <number>`；SnackBar「完成」。
- `"默认"` → `adb -s <serial> shell settings delete secure sysui_rounded_content_padding`；SnackBar「完成」。
- 空白項→不執行。
- 與 `StaIconNum2` 一樣在 `SelectedIndexChanged` 立即執行，沒有「套用」按鈕。

### 4.5 去除 WiFi x/!（`Killx_Click`，5859-5866）

依序執行四條（全部 `shell settings put global`）：

```text
captive_portal_http_url  "http://connect.rom.miui.com/generate_204"
captive_portal_https_url "https://connect.rom.miui.com/generate_204"
time_zone                Asia/Shanghai
ntp_server               ntp1.aliyun.com
```

- 命令中 URL 有雙引號，但 `settings put` 會存不含引號的值。
- 無確認；之後對話框「操作完成！ / 可在WiFi连接时手动开关飞行模式查看是否生效」（單一按鈕）。

### 4.6 沉浸模式（`HideNav`、`HideSta`、`HideBoth`、`ReBoth`）

**原版重要耦合**：`HideNav`、`HideSta`、`HideBoth` 三個事件讀的是 `pkg.Text`（TabPage2 軟體管理的「软件包名」），不是本頁的 `ExPkg.Text`。因此：

- 若 TabPage2 的 `pkg` 空白→寫 `*`（全部）。
- 若 `pkg` 有內容（例如 `com.android.settings`）→字串直接接在 `=` 後。
- 本頁 `ExPkg`（排除軟件）欄位完全沒有被讀取；`MaterialLabel15` 的說明對不上實際輸入來源。

實際命令：

| 按鈕 / 事件 | 行號 | 命令 | 無確認 |
|---|---|---|---|
| `HideNav.Click` | 5916-5927 | 若 `pkg.Text==""`：`adb -s <serial> shell settings put global policy_control immersive.navigation=*`；否則 `... immersive.navigation=<pkg.Text>` | SnackBar「沉浸导航栏」 |
| `HideSta.Click` | 5929-5940 | 同上，key 改 `immersive.status` | SnackBar「沉浸状态栏」 |
| `HideBoth.Click` | 5942-5953 | 同上，key 改 `immersive.full` | SnackBar「全部沉浸」 |
| `ReBoth.Click` | 5955-5959 | `adb -s <serial> shell settings put global policy_control immersive.full=null` | SnackBar「已恢复」 |

- 原版每次 `policy_control` 都是整串覆蓋，不會與其他 immersive 模式合併。
- `ReBoth` 設 `=null` 而不是 `settings delete global policy_control`，且只覆蓋 `immersive.full=null`。
- 無錯誤檢查。

### 4.7 事件對照補充

| 事件 | 行號 | 備註 |
|---|---|---|
| `StaIconNum2.SelectedIndexChanged` | 5868-5914 | 見 §4.4 |
| `IconMargin.SelectedIndexChanged` | 5816-5857 | 見 §4.4 |
| `MaterialButton3` | 無事件 | 死按鈕；文字的「沉浸状态栏」功能實際在 `HideSta` |
| 各圖示 `CheckBox` | 無事件 | 只被 `HideStaIco_Click` 讀取，無持久化 |

### 4.8 Rust 版對照

| 功能 | 狀態 | 說明 |
|---|---|---|
| 狀態欄圖示 12 項＋顯秒＋旋轉提示、寫入 `icon_blacklist/clock_seconds/show_rotation_suggestions` | Rust 版目前有 | Rust 有相同 12 個 token；`to_blacklist()` 固定前綴 `rotate,ime`，順序與原版大致相同 |
| 讀取目前值進 UI | Rust 版行為不同 | 原版不讀，Rust 進入頁面載入 `settings get` 並回填勾選 |
| `sysui_qqs_count` 3–9／預設、`sysui_rounded_content_padding` 0/5/10/15/20/30/預設 | Rust 版目前有 | Rust 有相同命令；原版是選單一選即送，Rust 有「套用」/「恢復預設」按鈕 |
| 去除 WiFi x/! 的四條 settings | Rust 版目前有 | Rust 單一 shell 以 `;` 串接；命令值相同 |
| 沉浸模式 navigation/status/full、全部恢復 | Rust 版目前有 | Rust 使用獨立 `sysui_pkg_input`，原版誤用 TabPage2 的 `pkg`；此為行為不同（原版 bug，Rust 修正） |
| `ReBoth` 設 `immersive.full=null` | Rust 版目前有 | 相同 |
| `Killx` 完成後的操作提示對話框 | Rust 版缺 | Rust 只在狀態列顯示，不彈「操作完成」 |
| Android >10 警告（只提示一次） | Rust 版缺 | Rust 無此提示 |
| 原版死 `MaterialButton3`、`ExPkg`、`MaterialLabel12` | Rust 版缺 | 非功能；但 `ExPkg` 原版 bug 不建議原樣重現 |

---

## 5. TabPage10 — 电池管理（SelectedIndex 4）

### 5.1 UI 控件

| 控件 | 類型 | 資源文字 / Hint / 選項 | 備註 |
|---|---|---|---|
| `TabPage10` | TabPage | `电池管理` | 進入時啟動兩個執行緒 |
| `Label14` | MaterialLabel | `电池信息` | 標題，無事件 |
| `Label36` | MaterialLabel | `自动统计` | 點擊切換精簡模式（見 §5.6） |
| `Label15` | MaterialLabel | `电池模拟` | 標題，無事件 |
| `MaterialButton12` | MaterialButton | `启动` | **未綁事件的死按鈕** |
| `MaterialCard13` | MaterialCard | 無文字 | 電池模擬卡片 |
| `SetACCharge` | MaterialSwitch | `模拟直流充电` | 勾選→`set ac 1` |
| `SetUSBCharge` | MaterialSwitch | `模拟USB充电` | 勾選→`set usb 1` |
| `SetWirelessCharge` | MaterialSwitch | `模拟无线充电` | 勾選→`set wireless 1` |
| `SetNoCharge` | MaterialSwitch | `模拟非充电` | 勾選→`set status 1` |
| `RestoreBat` | MaterialButton | `恢复真实电池参数` | `dumpsys battery reset` |
| `BatPer` | MaterialTextBox2 | Hint `电量(%)` | 手動輸入 |
| `ChangeBatPer` | MaterialButton | `修改` | 依 `BatPer` 設 level |
| `BatVol` | MaterialTextBox2 | Hint `温度(℃)` | 名稱 voltage 但實際是溫度 |
| `ChangeBatVol` | MaterialButton | `修改` | 依 `BatVol` 設 temp |
| `MaterialCard9` | MaterialCard | 無文字 | 自動統計卡片 |
| `RecordTemp` | MaterialCheckbox | `记录电池输入功率` | 需 powerdumper + 無線連線 |
| `MaterialLabel16` | MaterialLabel | `时间, 电量, 温度`（勾選後變 `时间, 电量, 温度, 功率`） | CSV 表頭提示 |
| `SampleBat` | MaterialComboBox | Hint `采样`；選項 `1s,3s,5s,10s,30s,60s` | `StartIndex=1`（3s） |
| `BatStaStart` | MaterialButton | 初始 `启动`；執行中 `停止` | 控制 `TimerBat` |
| `batSta` | MaterialMultiLineTextBox | 無 Text | 統計文字區；可被使用者編輯 |
| `MaterialCard4` | MaterialCard | 無文字 | 原始 battery dump 卡片 |
| `MaterialButton11` | MaterialButton | 無 Text | **未綁事件的死按鈕** |
| `BatReadInfo` | MaterialMultiLineTextBox | 無 Text | 每 2 秒顯示完整 `dumpsys battery` |
| `BatSpec` | MaterialLabel | 初始 `Loading...` | 解析後的電量/電壓/溫度 |
| `MaterialDivider6` | MaterialDivider | `MaterialDivider6` | 分隔線 |

### 5.2 進入分頁與背景輪詢

#### 進入分頁（case 4，`4989-4993`）

- `runCmd.CheckConnection`。
- `new Thread(GetBatInfo).Start()`。
- `new Thread(GetBatSpecInfo).Start()`。

#### `GetBatInfo`（`5121-5137`）

- 迴圈：`BatReadInfo.Text = SC("adb -s <serial> shell dumpsys battery")`。
- 只要 `MaterialTabControl1.SelectedIndex == 4`，`Sleep(2000)` 後重跑；離開分頁後，下一輪醒來時才停止。
- 每 2 秒完整覆蓋文字區，不累積。

#### `GetBatSpecInfo`（`5140-5158`）

用三條各含 `| findstr` 的 `dumpsys battery` 查詢：

1. `level`：`":"` 後取整數。
2. `voltage`：以 `"voltage: "` 分割；輸出含 `Max charging voltage:` 時取 index 2，否則 index 1；去掉 `voltage:`、轉 double、`/1000` 成 V。
3. `temp`：`"temperature:"` 後取數字、`/10` 成 ℃。
4. `BatSpec.Text = "电量：" + level + "%  电压：" + V + "V  温度：" + ℃ + "℃"`。
5. **任何例外**：對話框「ERROR / 无法获取电池信息！」/「确定」，然後 `ProjectData.EndApp()` **直接結束整個程式**。

注意與 §1.2 首頁 `batLabel` 的解析相同，但這裡失敗是致命退出。Rust 目前不會退出程式。

### 5.3 電池模擬開關（`MaterialCard13`）

四個 switch 的 `CheckedChanged` 共用「互斥」模式：勾選自己時取消其他三個的 checked，再送命令；取消勾選自己時（或別人取消自己時）送 `reset`。實際每個 switch 可能因互斥而連續觸發多條 `reset`。

| 控件 / 事件 | 行號 | Checked=true 命令 | Checked=false 命令 | SnackBar（true / false） |
|---|---|---|---|---|
| `SetNoCharge` | 6023-6038 | `adb -s <serial> shell dumpsys battery set status 1`；並將 AC/Wireless/USB 設 false | `... shell dumpsys battery reset` | 「模拟非充电」/「已恢复真实电池信息」 |
| `SetWirelessCharge` | 6040-6055 | `... dumpsys battery set wireless 1`；並將 AC/USB/NoCharge 設 false | `... dumpsys battery reset` | 「模拟无线充电」/「已恢复真实电池信息」 |
| `SetUSBCharge` | 6328-6343 | `... dumpsys battery set usb 1`；並將 AC/Wireless/NoCharge 設 false | `... dumpsys battery reset` | 「模拟USB充电」/「已恢复真实电池信息」 |
| `SetACCharge` | 6345-6360 | `... dumpsys battery set ac 1`；並將 Wireless/USB/NoCharge 設 false | `... dumpsys battery reset` | 「模拟直流充电」/「已恢复真实电池信息」 |
| `RestoreBat.Click` | 6057-6061 | `adb -s <serial> shell dumpsys battery reset` | — | 「已恢复真实电池信息」 |

- 全部即時執行，無確認、不看命令結果、不更新 `BatSpec`（除非 2 秒輪詢或重新進頁）。
- 交替勾選不同電源時，前一個 switch 被設 false 會先觸發 reset，最後選中的 switch 再送出 set；互斥順序由程式碼固定（見上表）。

### 5.4 手動修改電量與溫度

#### `ChangeBatPer_Click`（`6063-6070`）

- 無輸入驗證。
- 確認：「二次确认 / 修改电量为 <BatPer.Text>% ?」/「确定」/「取消」。
- 確認後：`adb -s <serial> shell dumpsys battery set level <BatPer.Text>`。
- SnackBar「已修改电量为 <BatPer.Text>%」。
- 失敗/非數字由 UI 執行緒例外處理，沒有友善錯誤。

#### `ChangeBatVol_Click`（`6072-6085`）

- 先 `Conversions.ToDouble(BatVol.Text)`；非數字直接例外。
- 確認：「二次确认 / 修改电池温度为 <num>℃ ?」/「确定」/「取消」。
- 確認後若 `num < -273.15`：對話框「????? / 开尔文的棺材板压不住了！」並返回，不送命令。
- 否則：`adb -s <serial> shell dumpsys battery set temp <num * 10>`（原碼字串拼接 double 相乘結果；通常為整數，例如 30.5→`305`）。
- SnackBar「已修改温度为 <num>℃」。

### 5.5 自動統計（`TimerBat` / `powerdumper`）

#### `RecordTemp_CheckedChanged`（`6880-6909`）

勾選時：

1. `GetApkExist("com.jamcz.powerdumper")`。
   - 未安裝：對話框「App未安装 / 请先安装《功率计》App」，主按鈕「去安装」，取消「取消」。按「去安装」→ 開 `https://www.bilibili.com/video/BV1ScKmzUEbr`；`RecordTemp.Checked=false`；結束。
2. 否則若 `!ConnDevice.Text.Contains(":")`：
   - 對話框「切换连接模式 / 请使用无线调试连接」；`RecordTemp.Checked=false`；結束。
3. 否則：
   - `adb -s <serial> shell am force-stop com.jamcz.powerdumper`
   - `adb shell am start -n com.jamcz.powerdumper/.MainActivity`（**沒有 `-s`，使用預設裝置**）
   - SnackBar「已启动《功率计》App，可锁屏后自动读取功率」
   - `MaterialLabel16.Text = "时间, 电量, 温度, 功率"`

取消勾選時：`MaterialLabel16.Text = "时间, 电量, 温度"`。

#### 取樣選單與按鈕（`BatStaStart_Click`，`6944-7000`）

- `SampleBat.SelectedItem` → `TimerBat.Interval`：

| 選項 | 實際 Interval |
|---|---:|
| `1s` | 1000 ms |
| `3s` | 3000 ms |
| `5s` | 5000 ms |
| `10s` | 10000 ms |
| `30s` | 30000 ms |
| `60s` | **30000 ms（原版 bug，非 60000）** |

- 每次按下按鈕 `n++`，`time=0`。
- 啟動/停止條件不是獨立 bool，而是 `(double)n / 2.0 % 1.0 != 0.0`，等價於 `n` 為奇數→啟動，偶數→停止。
  - `n` 同時被 `TimerDiag_Tick` 每秒加一、小米提示設為 3、Scripts 分頁設為 0，因此按按鈕當下的奇偶不穩定；這是原版實際 bug。
- 啟動時：
  - `batSta.Text = ""`；`TimerBat.Enabled=true`；按鈕 icon 換停止，文字「停止」。
  - 立即讀第一個樣本並插入 `batSta.SelectedText`（不是 Append）：`00:00:00,<level>,<temp>\r\n`；若 `RecordTemp.Checked` 則再接功率欄。
- 停止時：`TimerBat.Enabled=false`；按鈕 icon 換播放，文字「开始」。
- `TimerBat` 不隨分頁切換停止；只要已啟用，離開電池頁仍每 `Interval` 觸發。

#### `TimerBat_Tick`（`6295-6326`）

1. `time += TimerBat.Interval / 1000`（用整數秒；60s 選項因 interval=30000 只加 30）。
2. 格式化：`TimeSpan(TimeSpan.TicksPerSecond * time)`，輸出 `HH:mm:ss`（`Hours` 會在 24 小時後回繞）。
3. 讀取：
   ```text
   adb -s <serial> shell dumpsys battery | findstr "temperature: level:"
   ```
   原碼以 `"temperature:"` 分割：
   - `Arr[0]` 去 `level:` 後轉整數。
   - `Arr[1]` 轉 double 後 `Round(... / 10.0, 2)`。
4. 若 `RecordTemp.Checked`：
   ```text
   adb shell dumpsys activity com.jamcz.powerdumper/.MainActivity power | findstr P=
   ```
   - 無 `-s`；結果字串刪掉所有 `P=` 與 `W`（原碼 `Strings.Replace(expr, "W", "", 1, -1)`）。
   - 追加為第四欄，**不補 `\r\n`**，由裝置輸出換行與下一次插入可能混在一起。
5. 非 `RecordTemp`：`HH:mm:ss,<level>,<temp>\r\n`。
6. `batSta.SelectedText = line; batSta.Focus(); batSta.ScrollToCaret();`。
7. 例外：`HH:mm:ss      设备已断开  \r\n`。

CSV 欄位（原版只顯示在 `batSta` 文字框，**不寫入任何檔案**）：

- 預設：`時間(HH:mm:ss), 電量(整數), 溫度(℃, 兩位小數)`
- 勾選功率：`時間(HH:mm:ss), 電量, 溫度, 功率(原字串)`
- 第一行在按下啟動當下直接顯示 `00:00:00,...`；標頭是 `MaterialLabel16`，不是 CSV 檔案內容。
- `powerdumper` 功率命令要求 `com.jamcz.powerdumper` 已安裝且連線為無線（serial 含 `:`）；也因命令沒 `-s`，多裝置時會走預設裝置。

### 5.6 `Label36_Click`：精簡統計模式（`6622-6634`）

點擊「自动统计」文字：

- `Label14.Visible=false`（電池信息標題）
- `MaterialCard4.Visible=false`（原始 dump 卡片）
- `MaterialCard13.Visible=false`（模擬卡片）
- `Label15.Visible=false`（電池模擬標題）
- `Label36.Left=40`；`MaterialCard9.Left=40`
- `xpkjWidth=450`；`Width=450`；`WindowState=Minimized` 後立刻 `Normal`。
- 效果：只留自動統計卡片與原本就存在的死按鈕 `MaterialButton12`；`Main_Load2` 之後的 Activated 也會維持 450 寬。
- 沒有任何 UI 路徑可還原被隱藏的卡片（重開程式才會恢復）；「自动统计」標題仍在原位可再次點，但無助於復原。

### 5.7 事件對照補充

| 事件 | 行號 | 備註 |
|---|---|---|
| `TimerBat.Tick` | 6295-6326 | 見 §5.5 |
| `RecordTemp.CheckedChanged` | 6880-6909 | 需 powerdumper + 無線 |
| `BatStaStart.Click` | 6944-7000 | toggle 受全域 `n` 奇偶影響 |
| `Label36.Click` | 6622-6634 | 精簡模式，不可由 UI 還原 |
| `Label14` / `Label15` | 無事件 | 標題文字；`Label15_Click` 未接線 |
| `MaterialButton12` / `MaterialButton11`（battery） | 無事件 | 死按鈕 |

### 5.8 Rust 版對照

| 功能 | 狀態 | 說明 |
|---|---|---|
| 顯示電量、狀態、電源、溫度、電壓 | Rust 版目前有 | Rust 讀 `overview.battery`；原版另有每 2 秒原始 `dumpsys battery` 區 |
| 每 2 秒原始 battery dump 更新 | Rust 版缺 | 原版 `GetBatInfo` 迴圈；Rust 僅手動重新讀取 |
| `GetBatSpecInfo` 開頁即解析，錯誤即退出程式 | Rust 版行為不同 | Rust 不退出，且解析穩健 |
| 模擬電量、模擬溫度、重置 | Rust 版目前有 | Rust 有範圍限制；原版無範圍（溫度只擋 < -273.15） |
| 電量/溫度修改確認、重置確認 | Rust 版行為不同 | 原版兩個 `set` 都有確認、`reset` 無確認；Rust 則 `set` 無確認、重置有確認 |
| AC/USB/無線/非充電四種模擬開關 | Rust 版缺 | 原版 `set ac/usb/wireless 1`、`set status 1` 與互斥重置 |
| 自動統計 `TimerBat`（時間/電量/溫度 CSV） | Rust 版缺 | 原版 UI 文字框、1/3/5/10/30/60s 取樣；Rust 無 |
| 功率計 `com.jamcz.powerdumper` 聯動與第四欄功率 | Rust 版缺 | 原版需 App 安裝、無線 ADB，且用無 `-s` 的命令 |
| `RecordTemp` 表頭切換、首次提示、安裝連結 | Rust 版缺 | 原版連到 Bilibili 教學 |
| `Label36` 精簡自動統計模式 | Rust 版缺 | 原版縮成 450 寬並隱藏電池信息/模擬卡片 |
| 原版 `TimerDiag`/`n` 共用造成的 toggle 不穩定 | Rust 版缺 | 屬原版 bug，不建議照抄；若 1:1 須模擬 `n` 狀態 |
| 原版電池頁死按鈕、`Label14`/`Label15` 無事件 | Rust 版缺 | 非功能 |

---

## 6. TabPage5 — 无级调节（SelectedIndex 5）

### 6.1 UI 控件

| 控件 | 類型 | 資源文字 / Hint / 選項 | 備註 |
|---|---|---|---|
| `TabPage5` | TabPage | `无级调节` | 進入時啟動 `GetFontInfo` 與 `GetAniSpeed` |
| `MaterialLabel17` | MaterialLabel | `锁屏时间` | |
| `MaterialLabel18` | MaterialLabel | `动画速度` | |
| `MaterialLabel19` | MaterialLabel | `字体大小倍数` | |
| `MaterialLabel20`、`MaterialLabel21`、`MaterialLabel22`、`MaterialLabel23`、`MaterialLabel24` | MaterialLabel ×5 | `1x`,`0`,`2x`,`3x`,`4x` | 刻度標示 |
| `MaterialLabel25`、`MaterialLabel26`、`MaterialLabel27`、`MaterialLabel28`、`MaterialLabel29` | MaterialLabel ×5 | `4x`,`3x`,`2x`,`0`,`1x` | 刻度標示 |
| `MaterialButton4` | MaterialButton | `修改` | **未綁事件的孤立按鈕（實際鎖屏修改在 `AutoLockScreen`）** |
| `MaterialCard7` | MaterialCard | 無文字 | 鎖屏時間卡片 |
| `LockDuraNow` | MaterialLabel | 初始 `Loading...` | `当前锁屏时间：<秒> s` |
| `LockScrDura` | MaterialTextBox2 | Hint `自动锁屏时间(s)` | |
| `AutoLockScreen` | MaterialButton | `修改` | 確認後套用鎖屏秒數 |
| `MaterialCard6` | MaterialCard | 無文字 | 動畫速度卡片 |
| `WinAnmiSlider` | MaterialSlider | Text `窗口` | 值換算 `value*0.04x`；**原版事件實際為空重載（見 §6.3）** |
| `DuraAnmiSlider` | MaterialSlider | Text `过渡` | `value*0.04x` |
| `ProgAnmiSlider` | MaterialSlider | Text `程序` | `value*0.04x` |
| `AniSpeedW` | MaterialLabel | 初始 `Loading...` | `窗口：<x>x` |
| `AniSpeedD` | MaterialLabel | 初始 `Loading...` | `过渡：<x>x` |
| `AniSpeedP` | MaterialLabel | 初始 `Loading...` | `程序：<x>x` |
| `MaterialCard5` | MaterialCard | 無文字 | 字體縮放卡片 |
| `FontInfo` | MaterialLabel | 初始 `Loading...` | `当前倍数：<x>x` |
| `FontSetInfo` | MaterialLabel | 初始 `Loading...` | `设定倍数：<x>x` |
| `SysFontSlider` | MaterialSlider | Text `缩放` | 值換算 `value*0.04x` |

滑桿初始 `Value`：`SysFontSlider=75`、`ProgAnmiSlider=75`、`DuraAnmiSlider=100`、`WinAnmiSlider=100`（`Main.cs:9342-9390`）。MaterialSlider 最大值/刻度由原版控件預設，乘數固定 0.04。

### 6.2 進入分頁與讀取

#### 進入分頁（case 5，`4994-4998`）

- `CheckConnection`，啟動 `GetFontInfo` 與 `GetAniSpeed` 兩條執行緒。

#### `GetFontInfo`（`5052-5069`）

1. `adb -s <serial> shell settings get system font_scale` → double。
2. `SysFontSlider.Value = round(num / 0.04)`。
3. `FontInfo.Text = "当前倍数：" + num + "x"`。
4. `FontSetInfo.Text = "设定倍数：" + num + "x"`。
5. 同時讀 `adb -s <serial> shell settings get system screen_off_timeout`，去除 CRLF、`/1000.0`：
   `LockDuraNow.Text = "当前锁屏时间：" + <秒> + " s"`。
6. 任何例外：對話框「ERROR / 无法获取字体大小！」。

#### `GetAniSpeed`（`5071-5096`）

1. 三條命令（原碼有重複的 `-s`，照抄）：
   - `adb -s <serial> -s <serial> shell settings get global window_animation_scale`
   - `... transition_animation_scale`
   - `... animator_duration_scale`
2. 解析 double 並顯示：
   - `AniSpeedW.Text="窗口：" + value + "x"`
   - `AniSpeedD.Text="过渡：" + value + "x"`
   - `AniSpeedP.Text="程序：" + value + "x"`
3. 滑桿值 = `round(value / 0.04)`（Window/Dura/Prog）。
4. 例外：三個標籤都設「窗口：未设置」「过渡：未设置」「程序：未设置」。

### 6.3 事件與換算

#### 字體滑桿（`SysFontSlider`）

| 事件 | 行號 | 行為 |
|---|---|---|
| `MouseMove` → `SysFontSlider_Scroll` | 6087-6090 | `FontSetInfo.Text = "设定倍数：" + Value*0.04 + "x"`（只更新預覽） |
| `MouseUp` → `SysFontSlider_Click2` | 6092-6097 | `adb -s <serial> shell settings put system font_scale <Value*0.04>`；更新 `FontInfo`；SnackBar「设定倍数：<Value*0.04>x」，2000 ms |

- 無確認；放開滑鼠即套用。
- 套用值直接用 `(double)Value * 0.04` 字串（.NET 當前文化格式）。

#### 動畫滑桿

| 控件 | MouseMove 行號 | MouseUp 行號 | 命令 |
|---|---|---|---|
| `ProgAnmiSlider` | 6109-6112 | 6128-6133 | `adb -s <serial> shell settings put global animator_duration_scale <Value*0.04>` |
| `DuraAnmiSlider` | 6104-6107 | 6121-6126 | `adb -s <serial> shell settings put global transition_animation_scale <Value*0.04>` |
| `WinAnmiSlider` | **6774-6776（空）** | **6778-6780（空）** | 表意命令在 `6099-6102`（MouseMove）/`6114-6119`（MouseUp），但事件綁定時選到 `MouseEventArgs` 空重載；原版 UI 實際上不會套用 Window 動畫 |

`WinAnmiSlider` 的詳細說明：

- 屬性 setter（`Main.cs:1931-1935`）以 `MouseEventHandler` 綁 `WinAnmiSlider_Click` / `WinAnmiSlider_Click2`。
- 這兩個方法各有兩個重載：`(object, EventArgs)`（6099/6114，真正送命令）與 `(object, MouseEventArgs)`（6774/6778，空實作）。
- C# 對 `MouseEventHandler` 的方法群組轉換會優先選參數完全匹配的 `MouseEventArgs` 重載（已用 .NET Framework 4 編譯器與 `System.Windows.Forms.MouseEventHandler` 實測），所以 MouseMove/MouseUp 進入空方法；`WinAnmiSlider_Click_1`（6770-6772）也是空。
- 若以 UI 行為 1:1 為準，Window 動畫滑桿應視為**無作用**；若以功能意圖為準，命令是 `settings put global window_animation_scale <Value*0.04>`。
- 同理 `ExtApk` 的 `MouseWheel` 也綁到空 `MouseEventArgs` 重載（6766-6768），詳見 §2.3。

SnackBar（Dura/Prog 生效時）：

- 「过渡动画倍数：<x>x」
- 「程序动画倍数：<x>x」

#### 自動鎖屏（`MaterialButton4_Click_1`，6135-6143）

- 取 `LockScrDura.Text`。
- 確認：「二次确认 / 修改自动锁屏时间为 <LockScrDura.Text>s ?」/「确定」/「取消」。
- 命令：`adb -s <serial> shell settings put system screen_off_timeout <double(LockScrDura.Text) * 1000>`。
- SnackBar「已修改自动锁屏时间为 <LockScrDura.Text>s」。
- 立即重讀 `settings get system screen_off_timeout`，更新 `LockDuraNow`。
- 無範圍/整數驗證；非數字在確認前就可能例外。

### 6.4 事件對照補充

| 事件 | 行號 | 備註 |
|---|---|---|
| `MaterialButton4`（孤立 `修改`） | 無事件 | 死控件 |
| `SysFontSlider.MouseMove/MouseUp` | 6087-6090 / 6092-6097 | 見 §6.3 |
| `DuraAnmiSlider.MouseMove/MouseUp` | 6104-6107 / 6121-6126 | 見 §6.3 |
| `ProgAnmiSlider.MouseMove/MouseUp` | 6109-6112 / 6128-6133 | 見 §6.3 |
| `WinAnmiSlider` | 6099-6119（意圖）、6774-6780（空重載） | 原版實際無效 |

### 6.5 Rust 版對照

| 功能 | 狀態 | 說明 |
|---|---|---|
| 字體縮放、三種動畫縮放、螢幕逾時讀取/套用 | Rust 版目前有 | 都在 Rust 的「顯示與系統」分頁，不在獨立無級調節頁 |
| 獨立「无级调节」分頁與滑桿（0–100、0.04 步進、放開即套用） | Rust 版缺 | Rust 用 DragValue + 套用按鈕；無 0/1x/2x/3x/4x 刻度 |
| 字體滑桿上限約 4x、動畫滑桿上限約 4x | Rust 版行為不同 | Rust 字體 0.5–2.0，動畫 0–3.0；原版以 Value 0..100 ×0.04 可到 4x |
| 鎖屏以秒輸入、自動乘 1000 | Rust 版行為不同 | Rust 直接編輯毫秒，另有「永不」按鈕（原版無） |
| 原版 Window 動畫滑桿失效 | Rust 版行為不同 | Rust 一次套用三種動畫；原版 Window 滑桿因重載為空不送命令 |
| 修改鎖屏時間的二次確認 | Rust 版行為不同 | 原版有；Rust 套用逾時無確認 |
| 字體/動畫套用不需額外確認 | Rust 版目前有 | 兩版都不彈確認；差別在原版 MouseUp 即送、Rust 需按「套用」 |

---

## 7. TabPage6 — 控机脚本（SelectedIndex 6）

### 7.1 UI 控件

| 控件 | 類型 | 資源文字 / Hint / 選項 | 備註 |
|---|---|---|---|
| `TabPage6` | TabPage | `控机脚本` | 進入時載入 Script 目錄與初次教學 |
| `MaterialLabel30` | MaterialLabel | `自动化控机脚本` | 標題 |
| `MaterialButton14` | MaterialButton | `保存并运行` | **未綁事件的死按鈕** |
| `SAR` | MaterialButton | `保存并运行` | 實際保存並執行按鈕 |
| `Card10` | MaterialCard | 無文字 | 插入腳本工具卡片 |
| `MaterialLabel32` | MaterialLabel | `插入脚本` | |
| `AutoDelay` | MaterialSwitch | `自动延时` | 被子表單讀取，決定是否插入 1 秒 delay |
| `TouchSimu` | MaterialButton | `触摸模拟` | 開 TouchSimuCtl 子表單 |
| `BtnSimu` | MaterialButton | `按键模拟` | 開 keySimu2Gen |
| `SoftSimu` | MaterialButton | `软件控制` | 開 softSimu2Gen |
| `SysSimu` | MaterialButton | `系统控制` | 開 sysCtl2Gen |
| `ScriptSimu` | MaterialButton | `脚本控制` | 開 runCtl2Gen |
| `Card9` | MaterialCard | 無文字 | 腳本選擇卡片 |
| `MaterialLabel33` | MaterialLabel | `脚本选择` | |
| `FileBat` | FileListBox | 無文字 | `Path=exe\Script`、`Pattern=*.bat` |
| `NewScript` | MaterialButton | `新建` | 開 newScriptFile2Gen |
| `ReFS` | MaterialButton | `刷新` | `FileBat.Refresh()` |
| `MaterialCard8` | MaterialCard | 無文字 | 編輯區卡片 |
| `MaterialLabel31` | MaterialLabel | `脚本编辑区` | |
| `BatScript` | MaterialMultiLineTextBox | 初始（進入時）`未选择脚本` | 實際是 `.bat` 全文編輯器 |

### 7.2 進入分頁（case 6，`4999-5021`）

1. `runCmd.CheckConnection`。
2. `n = 0`（會影響電池統計 toggle）。
3. 若 `assHelp == false`：
   - 對話框「提示 / 初次使用请观看视频教程」/「去观看且不再提示」。
   - 開 `https://www.bilibili.com/video/BV1RS4y1D7zg/`。
   - 設 `assHelp=true`，Save。
4. `FileBat.Path = Application.StartupPath + "\Script"`；`FileBat.Pattern="*.bat"`；`FileBat.Refresh()`。
5. 將編輯器與所有工具按鈕禁能：
   `BatScript.Enabled=false`、`AutoDelay.Enabled=false`、`ScriptSimu/SysSimu/SoftSimu/BtnSimu/TouchSimu/SAR.Enabled=false`。
6. `BatScript.Text="未选择脚本"`。

### 7.3 檔案操作與執行

#### `FileBat_SelectedIndexChanged`（`7084-7107`）

- 路徑：`Application.StartupPath + "\Script\" + FileBat.FileName`。
- `File.ReadAllText(path)` 讀入 `BatScript.Text`（無 encoding 指定，.NET 讀 UTF-8/ANSI 偵測）。
- 啟用 editor、AutoDelay、五個 Simu 按鈕、SAR。
- 游標移到結尾，`ScrollToCaret`、`Focus`。
- 讀檔失敗被吞掉，控件保持禁用。

#### `NewScript_Click`（`7109-7112`）→ `newScriptFile2Gen`

子表單（`newScriptFile2Gen.cs`）欄位：

- TextBox1 Hint `名称`；TextBox2 Hint `作者`；TextBox3 Hint `时间`（`NewScript_Load` 時寫入 `DateAndTime.Now`）。
- CreateNew 按鈕文字 `创建`，事件 `ChangeBatPer_Click`（`newScriptFile2Gen.cs:259-272`）：
  1. 組出 `TextBox4`（隱藏/多行）模板：
     ```bat
     chcp 65001
     @echo off 
     echo 脚本名称[<名称>]
     echo 作者[<作者>]
     echo 创建日期[<时间>]

     rem ======= 请从以下位置开始编辑脚本 =======

     ```
     （原碼每行以 `\r\n`，`@echo off ` 後有一個空格。）
  2. **先**顯示「完成 / 已在Script目录下保存了脚本！」（即使檔案已存在或尚未寫入也先顯示）。
  3. 目標：`exe\Script\<名稱>.bat`。
  4. 若檔案已存在：SnackBar「文件已存在！」，不覆蓋、不關閉。
  5. 否則 `File.WriteAllText(path, TextBox4.Text)`；呼叫 `MyProject.Forms.Main.FileBat.Refresh()`；關閉表單。

#### `SAR_Click`（`6253-6259`）

1. 路徑 `exe\Script\<FileBat.FileName>`。
2. `File.WriteAllText(path, BatScript.Text)`（直接覆蓋目前選中的 `.bat`，無確認）。
3. `Process.Start(path)`（由 Windows 執行 `.bat`，會開命令視窗）。
4. SnackBar「已启动」。

#### `ReFS_Click`（`7114-7117`）

- `FileBat.Refresh()`；不重新讀取目前編輯器內容。

### 7.4 五個腳本生成器子表單

所有生成器都直接 `MyProject.Forms.Main.BatScript.SelectedText = ...`，把片段插入主表單編輯器目前游標/選取位置；插入後關閉子表單。它們**不執行** adb，只產生要存入 `.bat` 的文字。大部分會依 `Main.AutoDelay.Checked` 追加 1 秒延遲片段。

#### 7.4.1 腳本控制 `runCtl2Gen`（`ScriptSimu`）

UI：`Label6` `循环`、`Label13` `延时`、`TextBox6` Hint `延时`、`TextBox1` Hint `变量名` 預設 `n`、`TextBox2` Hint `循环次数`、`LoopOK` `确定`、`DelayOK` `确定`。

- `LoopOK_Click`（`runCtl2Gen.cs:348-357`）：

  ```bat
  set <V>=0
  :<V>
  set /a <V>+=1
  If %<V>%==<N+1> goto  <V><V>
  echo 第 %<V>% 次循环

  goto <V>
  :<V><V>
  ```
  - `N = TextBox2.Text + 1`（整數）。使用者輸入 3 → 條件 `==4`，實際 echo 1、2、3 共 3 次，第 4 次跳過。
  - 若 `AutoDelay.Checked`，再插入：
    ```bat
    echo 延时1秒
    choice /t 1 /d y /n >nul 
    ```
  - 片段在條件跳轉後、下一段之前插入；縮排/空白依原字串。
- `DelayOK_Click`（`359-363`）：
  ```bat
  echo 延时<TextBox6.Text>秒
  choice /t <TextBox6.Text> /d y /n >nul 
  ```

#### 7.4.2 系統控制 `sysCtl2Gen`（`SysSimu`）

UI 標題 `系统控制`；左側按鈕「关机(Poweroff)」「重启(Reboot)」「恢复模式(Recovery)」「线刷模式(Fastboot)」；右側標題「发送字符」、TextBox1、`SaveOne`「确定」、提示「因安卓与简体中文Windows采用编码不同，导致不支持发送中文字符。仅支持英文、数字和符号」。

| 按鈕 | 方法行號 | 插入內容 |
|---|---|---|
| 关机 | `Button1_Click` 453-457 | `adb -s <serial> shell reboot -p\r\necho 执行关机命令\r\n\r\n` |
| 重启 | `Button4_Click` 459-463 | `adb -s <serial> shell reboot\r\necho 执行重启命令\r\n\r\n` |
| Recovery | `Button3_Click` 465-469 | `adb reboot recovery\r\necho 进入Recovery\r\n\r\n`（**無 `-s`**） |
| Fastboot | `Button2_Click` 471-475 | `adb reboot fastboot\r\necho 进入Fastboot\r\n\r\n`（**無 `-s`**） |
| 发送字符 | `SaveOne_Click` 477-485 | `adb -s <serial> shell input text "<text>"\r\necho 发送字符：<text>\r\n\r\n` |

- 发送字符後，原碼檢查的是 `Main.CheckBox1.Checked`（TabPage3 的「显秒」checkbox），不是 `Main.AutoDelay.Checked`；若是則追加 1 秒延遲。這是原版 bug。

#### 7.4.3 軟體控制 `softSimu2Gen`（`SoftSimu`）

UI：`OperateType` Hint `操作`，選項 `启动软件`、`启动活动`、`强行停止`、`卸载软件`（預設 0）；`pkg` Hint `包名`，選「启动活动」時改 `包名/活动`；`SaveOne`「确定」。

| OperateType | 插入命令 |
|---|---|
| 启动软件 | `adb -s <serial> shell monkey -p <pkg> -c android.intent.category.LAUNCHER 1\r\necho 启动活动：<pkg>\r\n\r\n`（echo 仍寫「启动活动」） |
| 启动活动 | `adb -s <serial> shell am start -n <pkg>\r\necho 启动活动：<pkg>\r\n\r\n` |
| 强行停止 | `adb -s <serial> shell am force-stop <pkg>\r\necho 强制停止：<pkg>\r\n\r\n` |
| 卸载软件 | `adb -s <serial> shell pm uninstall <pkg>\r\necho 卸载软件：<pkg>\r\n\r\n` |

- 方法 `SaveOne_Click`（`softSimu2Gen.cs:222-261`）；`OperateType_SelectedIndexChanged`（`263-273`）只改 Hint。
- 若 `Main.AutoDelay.Checked`，追加 1 秒 delay 片段。

#### 7.4.4 按鍵模擬 `keySimu2Gen`（`BtnSimu`）

UI 按鈕：主页、返回、多任务、锁屏、截屏、静音；另有一個未接線的重複「静音」按鈕。

每個按鈕固定插入「adb 指令 + echo 中文說明 + 空行」，若 `Main.AutoDelay.Checked` 再插 1 秒 delay：

| 按鈕 | 方法行號 | 指令 |
|---|---|---|
| 主页 | 391-399 | `adb -s <serial> shell input keyevent 3\r\necho 模拟主页键\r\n\r\n` |
| 返回 | 401-409 | `adb -s <serial> shell input keyevent 4\r\necho 返回键\r\n\r\n` |
| 多任务 | 411-419 | `adb -s <serial> shell input keyevent 187\r\necho 多任务\r\n\r\n` |
| 锁屏 | 421-429 | `adb -s <serial> shell input keyevent 26\r\necho 锁屏\r\n\r\n` |
| 截屏 | 431-439 | `adb -s <serial> shell /system/bin/screencap -p /sdcard/screen.png\r\necho 截屏\r\n\r\n` |
| 静音 | 441-449 | `adb -s <serial> shell input keyevent 164\r\necho 静音\r\n\r\n` |

#### 7.4.5 觸摸模擬 `TouchSimuCtl`（`TouchSimu`）

UI（`TouchSimuCtl.cs`）：

- 標題 `触摸模拟`；區段 `单击`、`滑动`。
- `OperateType`（`操作`）選項 `点击`、`长按`。
- 單擊區：`TextBox10` Hint `横坐标`、`TextBox7` Hint `纵坐标`、`TextBox6` Hint `延时`（選「点击」時隱藏）。
- 滑動區：`TextBox1` Hint `横坐标1`、`TextBox4` Hint `纵坐标1`、`TextBox3` Hint `横坐标2`、`TextBox2` Hint `纵坐标2`、`TextBox5` Hint `延时`。
- `ShowTouch` `显示指针位置`、`HideTouch` `关闭指针位置`、`SaveOne` `确定`、`SaveSwipe` `确定`。
- 啟動時 `touchSimu_Load`（655-661）：視窗 560×410；TextBox6 隱藏；focus TextBox10。

| 操作 | 方法行號 | 插入命令 |
|---|---|---|
| SaveOne（点击） | 663-681 | `adb -s <serial> shell input tap <x> <y>\r\necho 点击：<x> <y>\r\n\r\n` |
| SaveOne（长按） | 663-681 | `adb -s <serial> shell input swipe <x> <y> <x> <y> <duration>\r\necho 点击：<x> <y>，持续 <duration> 毫秒\r\n\r\n`（原版 echo 誤寫「点击」） |
| SaveSwipe | 683-691 | `adb -s <serial> shell input swipe <x1> <y1> <x2> <y2> <duration>\r\necho 从：<x1> <y1> 滑动到 <x2> <y2>，持续 <duration> 毫秒\r\n\r\n` |
| ShowTouch | 705-709 | `adb -s <serial> shell settings put system pointer_location  1`（雙空格）；SnackBar「已开启指针坐标」 |
| HideTouch | 711-715 | `... pointer_location  0`；SnackBar「已关闭指针坐标」 |

- `SaveOne`（点击/长按）看 `Main.AutoDelay.Checked` 追加 1 秒；`SaveSwipe` 卻看 `Main.CheckBox1.Checked`（顯秒 bug），不看 AutoDelay。
- `OperateType_SelectedIndexChanged`（693-703）只控制 TextBox6 可見性。

### 7.5 Rust 版對照

| 功能 | 狀態 | 說明 |
|---|---|---|
| 多行控機腳本編輯與執行 | Rust 版目前有 | Rust `ui_scripts`/`Job::Script` 是**每行一條 adb shell 指令**；原版是 Windows `.bat` 編輯/執行，模型不同 |
| `.bat` 檔案儲存、讀取、覆蓋、由 Windows 執行 | Rust 版缺 | 原版 `Script\*.bat`、FileListBox、`Process.Start`、SAR |
| 新建腳本表單與模板 | Rust 版缺 | 名稱/作者/日期、`chcp 65001` 模板、建立到 Script 目錄 |
| 初次使用教學提示與外部影片 | Rust 版缺 | 原版 `assHelp` 狀態 |
| 自動延時開關 | Rust 版缺 | 原版 `AutoDelay` 控制生成器片段；Rust 是執行時全域 delay ms |
| 五個生成器（腳本/系統/軟體/按鍵/觸摸） | Rust 版缺 | 原版產生可嵌入 batch 的 adb 命令 + echo + `choice` 延遲；Rust 無子表單生成器 |
| 循環腳本片段（變數、次數、goto） | Rust 版缺 | 原版 runCtl2Gen |
| 發送文字（input text）、活動啟動、卸載等生成器片段 | Rust 版缺 | 原版 sysCtl2Gen/softSimu2Gen |
| 一鍵按鍵與 tap/swipe 執行 | Rust 版目前有 | Rust 在 Scripts 頁有按鈕與座標欄位（含 Enter）；原版是插入 batch 片段，且鎖屏/長按電源分在不同生成器 |
| 顯示/隱藏手機觸控指標 `pointer_location` | Rust 版缺 | 原版 TouchSimuCtl 有 `ShowTouch`/`HideTouch` |
| `input keyevent 164` 靜音 | Rust 版行為不同 | Rust 用 91（volume mute）；原版 Display 頁與生成器用 164 |
| 子表單「自动延时」誤用 CheckBox1 的 bug | Rust 版缺 | 原版 sysCtl/Touch 滑動生成器會看「显秒」；復刻時可修正但需註記 |
| 原版死按鈕 `MaterialButton14` | Rust 版缺 | 非功能 |

---

## 8. TabPage7 — ADB终端（SelectedIndex 7）

### 8.1 UI 控件

| 控件 | 類型 | 資源文字 / Hint | 備註 |
|---|---|---|---|
| `TabPage7` | TabPage | `ADB终端` | 進入時清空輸出、顯示目前模式 |
| `MaterialCard10` | MaterialCard | 無文字 | 終端卡片 |
| `commandText` | MaterialTextBox2 | Hint `输入 adb 或 adb shell 类型命令` | 單行輸入；KeyDown Return 才執行 |
| `resultArea` | TextBox | 無 Text | 多行輸出區；原版自動游標至結尾 |

設定頁另有 `ClearInput`、`ClearOutput` 兩個開關，但不在終端分頁上。

### 8.2 進入分頁：`SetADBPara`（case 7，`5030-5034`；方法 `5038-5050`）

- `runCmd.CheckConnection`。
- `resultArea.Text=""`。
- 啟動 `SetADBPara` 執行緒：
  - 若 `runCmd.CurrentMode()=="adb"`：
    - 追加 `当前模式：ADB\r\n`
    - 再追加 `adb -s <serial> devices` 的 stdout。
  - 否則：
    - 追加 `当前模式：FASTBOOT\r\n`
    - 再追加 `fastboot devices` 的 stdout。
- 原版沒有真正切換到 fastboot 模式的 UI；`CurrentMode` 實際只在沒有裝置時回 nodevices，因此多半會走 FASTBOOT 分支。

### 8.3 執行流程：`commandText_Click`（`6388-6416`）

只處理 `KeyDown` 且 `e.KeyCode == Keys.Return`：

1. 若設定 `clearO == true`：先 `resultArea.Text=""`。
2. 若輸入（不分大小寫）等於 `"adb shell"`：
   - 對話框「ERROR / shell后的命令为空！」；不執行。
3. 否則若 `!commandText.Text.Contains("--user 0")` 或對話框回傳值 `!= "OK"`：
   - 只有在輸入含 `--user 0` 時才會出現此對話框：
     - 「警告 / 强制卸载系统软件可导致无法开机！」主按鈕「取消操作」，`cancel=true`，次按鈕「继续卸载」。
     - 主按鈕回傳 `"OK"` → 整個 `else if` 不進入，命令不執行。
     - 次按鈕回傳 `"Cancel"` → 條件成立，繼續執行。
   - 若輸入不以 `"adb"` 開頭：
     - 對話框「ERROR / 非ADB命令！」（單一按鈕）；回傳 `"OK"` 時把 `commandText.Text` 設為空字串。
     - 之後仍會跑下面兩步，但送入 `runCmd.SC` 的是已被清空的字串，等於只執行 `cmd.exe /c `；不是真正執行非 adb 命令。
   - 追加：
     ```text
     [SED]:
     <commandText.Text>
     [RTN]:
     <runCmd.SC(commandText.Text) 的 stdout>
     ```
     每次以 `resultArea.SelectedText` 插入（目前游標位置，不一定是結尾）。
   - `commandText.isFocused = true`。
   - 若 `clearI == true`：`commandText.Text=""`。
4. 不看 adb exit code；stderr 不顯示在 `resultArea`（除非命令內自行處理）。
5. 可執行完整的 Windows cmd 命令列字串，例如 `adb shell ...`、`adb devices`、`adb -s ... install ...`，但開頭必須是 `adb`（大小寫敏感，原碼 `StartsWith("adb")`）。

### 8.4 其他事件

| 事件 | 行號 | 行為 |
|---|---|---|
| `ClearInput.CheckedChanged` | 6425-6436 | 切換 `clearI`，立即 Save |
| `ClearOutput.CheckedChanged` | 6438-6449 | 切換 `clearO`，立即 Save |
| `resultArea.TextChanged` | 6418-6423 | 把游標移到結尾、`ScrollToCaret()`、焦點移回 `commandText` |

設定分頁進入時會把 `clearI`/`clearO` 載入到這兩個 checkbox（見 §9）。

### 8.5 Rust 版對照

| 功能 | 狀態 | 說明 |
|---|---|---|
| 指令輸入、執行、輸出顯示、清空按鈕 | Rust 版目前有 | Rust 以單行 shell 子命令為模型，背景 Tokio 執行 |
| 執行完整 `adb ...` 命令列 | Rust 版行為不同 | 原版要求完整 adb 指令；Rust 固定為 `adb -s <serial> shell <command>`，不能直接跑 `adb install/push/reboot` |
| `--user 0` 警告與繼續卸載 | Rust 版缺 | 原版有額外警告 |
| 空 `adb shell` 檢查、非 adb 命令檢查 | Rust 版缺 | Rust 只忽略空白輸入，其他皆當 shell 字串執行 |
| `[SED]` / `[RTN]` 結果框架 | Rust 版行為不同 | Rust 輸出 `$ <cmd>` + 結果/錯誤，格式不同 |
| 執行後清空輸入/輸出選項 | Rust 版缺 | 原版在設定頁有兩個持久化開關；Rust 無 |
| 進入分頁顯示 ADB/FASTBOOT 模式與裝置清單 | Rust 版缺 | 原版 `SetADBPara`；Rust 無模式切換 |
| 游標自動跟隨輸出 | Rust 版行為不同 | 原版 `TextChanged` 會追到末尾；Rust 未見 scroll_to_end |

---

## 9. TabPage9 — 软件设置（SelectedIndex 8）

### 9.1 UI 控件

| 控件 | 類型 | 資源文字 / Hint / 選項 | 備註 |
|---|---|---|---|
| `TabPage9` | TabPage | `软件设置` | 進入時載入設定 |
| `MaterialLabel34` | MaterialLabel | `默认启动页` | |
| `DSPI` | MaterialComboBox | Hint `选择启动页`；選項 `主页,软件管理,显示设置,系统界面,电池管理,无级调节,控机脚本,ADB终端` | `StartIndex` 由 Main_Load 設為 `StartPageIndex`；選項只到 index 7 |
| `SaveDefPage` | MaterialButton | `保存` | 儲存目前 `defPage` |
| `MaterialLabel35` | MaterialLabel | `CPU频率更新间隔` | |
| `FreshSpeedText` | MaterialTextBox2 | Text `1000`；Hint `单位ms` | 由 Main_Load 載入 `freshSpeed` |
| `FreshSpeedBtn` | MaterialButton | `保存` | 儲存 CPU 輪詢間隔 |
| `MaterialLabel36` | MaterialLabel | `ADB终端` | 區段標題 |
| `ClearInput` | MaterialSwitch | `执行后清空输入` | `clearI` |
| `ClearOutput` | MaterialSwitch | `执行后清空输出` | `clearO` |
| `MaterialLabel37` | MaterialLabel | `截屏` | 區段標題 |
| `PushToPc` | MaterialSwitch | `同时推送到电脑` | `PushToPc`；影響截屏 pull |
| `PushToPcDel` | MaterialSwitch | `推送后删除手机内截屏` | `PushToPcDel`；初始 `Enabled=false` |
| `MaterialLabel38` | MaterialLabel | `软件安装/发送文件` | 區段標題 |
| `AllowDg` | MaterialSwitch | `允许降级安装` | `allowDowngrade` |
| `RePathOnPhone` | MaterialTextBox2 | Hint `手机端接收路径(以 / 结尾)` | `pushFilePath` |
| `SavaPath` | MaterialButton | `保存` | 儲存接收路徑 |
| `MaterialLabel39` | MaterialLabel | `窗口透明度`；`Visible=false` | 隱藏 |
| `ChangeOpaMinus` | MaterialButton | 無 Text；`Visible=false` | 隱藏 |
| `ChangeOpaPlus` | MaterialButton | 無 Text；`Visible=false` | 隱藏 |
| `MaterialLabel40` | MaterialLabel | `主题配色` | 區段標題 |
| `SwitchTheme` | MaterialButton | `切换` | 循環主題 1→5 |
| `MaterialButton9` | 無對應控件 | — | 未掛載，見 §10 |

### 9.2 進入分頁（case 8，`5022-5029`）

依序把設定載入控制項：

```text
AllowDg.Checked          = allowDowngrade
RePathOnPhone.Text       = pushFilePath
ClearInput.Checked       = clearI
ClearOutput.Checked      = clearO
PushToPc.Checked         = PushToPc
PushToPcDel.Checked      = PushToPcDel
```

`PushToPc.Checked` 的 setter 事件會控制 `PushToPcDel.Enabled`；`PushToPcDel` 初始 disabled 由 Designer/Resources 設定。

`FreshSpeedText` 不在這裡載入；它在 `Main_Load` 已由 `freshSpeed` 設為目前值（預設 `"1000"`）。`DSPI.StartIndex` 也在 `Main_Load` 設好；進入設定頁不會再依 `defPage` 重設。

### 9.3 事件與設定

| 控件 / 事件 | 行號 | 行為 | 設定讀寫 |
|---|---|---|---|
| `DSPI.SelectedIndexChanged` | 7043-7078 | 字串對照：`主页`→0、`软件管理`→1、`显示设置`→2、`系统界面`→3、`电池管理`→4、`无级调节`→5、`控机脚本`→6、`ADB终端`→7；只更新欄位 `defPage`，不立即切頁或儲存 | 寫記憶體 `defPage`；儲存見下 |
| `SaveDefPage.Click` | 6381-6386 | `StartPageIndex=defPage`；Save；SnackBar「已设置默认启动页面」 | `StartPageIndex` W |
| `FreshSpeedbtn.Click` | 6748-6759 | 見 §9.4 | `freshCpuSpeed` W；`freshSpeed` 記憶體 |
| `AllowDg.CheckedChanged` | 6362-6373 | 依 checked 寫 `allowDowngrade` 並 Save | `allowDowngrade` W |
| `SavaPath.Click` | 6375-6379 | 把 `RePathOnPhone.Text` 原樣寫 `pushFilePath` 並 Save | `pushFilePath` W |
| `ClearInput.CheckedChanged` | 6425-6436 | 寫 `clearI` 並 Save | `clearI` W |
| `ClearOutput.CheckedChanged` | 6438-6449 | 寫 `clearO` 並 Save | `clearO` W |
| `PushToPc.CheckedChanged` | 6479-6491 | checked：`PushToPc=true`、`PushToPcDel.Enabled=true`；unchecked：`PushToPc=false`、`PushToPcDel.Enabled=false`、`PushToPcDel.Checked=false`、`PushToPcDel=false`。**此方法沒有顯式 Save**，靠程式結束時 `AutoSaveSettings` | `PushToPc`、`PushToPcDel` W |
| `PushToPcDel.CheckedChanged` | 6493-6503 | checked→`PushToPcDel=true`，否則 false；**沒有顯式 Save** | `PushToPcDel` W |
| `SwitchTheme.Click` | 5961-6010 | 見 §9.5；寫 `DThemeNum` 並 Save | `DThemeNum` W |
| `ChangeOpaMinus.Click` | 6797-6810 | 不可見；`opa=max(0.3, opa-0.1)`，`ChangeOpaMinus.Enabled=false` if <=0.3；寫 `windowOpc` 並 Save | `windowOpc` W；沒有實際套用到 `Form.Opacity` |
| `ChangeOpaPlus.Click` | 6782-6795 | 不可見；`opa=min(1.0, opa+0.1)`；寫 `windowOpc` 並 Save | `windowOpc` W；無實際套用 |
| `FreshSpeedText` | 無事件 | 只在按保存時讀取 | — |

### 9.4 CPU 刷新間隔（`FreshSpeedbtn_Click`，6748-6759）

1. 先試 `Conversions.ToDouble(FreshSpeedText.Text)` 與 1000 比較。
2. 若 `<1000`：
   - 對話框「警告 / 刷新率太高会增加额外CPU负载，影响结果准确性」；主按鈕「继续设置」，`cancel=true`，次按鈕「放弃」。
   - 若回傳 `"Cancel"`（按「放弃」）：`FreshSpeedText.Text=""`，直接 return，不儲存。
3. 設 `freshCpuSpeed = Conversions.ToInteger(FreshSpeedText.Text)`，Save。
4. `freshSpeed = FreshSpeedText.Text`（記憶體字串；CpuFresher 下次 `Sleep(freshSpeed*0.9)` 生效）。
5. SnackBar「已设置刷新时间 <text>ms」。
6. 沒有整數/正數防呆：空字串或非整數會在 1 或 3 的轉型拋例外；`0` 低於 1000 可經警告後存成 0，會讓輪詢變成無延遲忙碌迴圈（原版 bug）。

### 9.5 主題切換（`SwitchTheme`，`MaterialButton2_Click_1`，5961-6010）

- 每次點擊 `colorNum++`。
- 1→主題 1，2→2，3→3，4→4，5→5；套用完 5 後把 `colorNum=0`，下次回 1。
- 起始 `colorNum=0`，但啟動時 `DThemeNum` 預設 3，因此第一次按「切换」會直接跳到主題 1（不是從 3 的下一色）。
- 每次套用後 `Invalidate()`、寫 `DThemeNum`、Save、呼叫 `ChangeCpuInfoColor(r,g,b)` 改所有 `cpu0Data`…`cpu11Data` 的 ForeColor。
- 色彩表（MaterialSkin `ColorScheme(Primary primary, Primary dark, Primary light, Accent accent, TextShade.WHITE)`）：

| 主題號 | primary / dark / light / accent | CPU 文字 RGB |
|---:|---|---|
| 1 | BlueGrey800 / BlueGrey900 / BlueGrey200 / LightBlue200 | (39, 50, 55) |
| 2 | Teal700 / Teal800 / Teal200 / DeepOrange200 | (0, 121, 107) |
| 3 | Indigo500 / Indigo700 / Indigo200 / Pink200 | (62, 81, 180) |
| 4 | RGB(64,78,231) / RGB(35,27,228) / RGB(200,203,239) / RGB(35,155,37) | (231, 79, 64) |
| 5 | RGB(166,152,1) / RGB(142,129,0) / RGB(224,185,221) / RGB(34,87,254) | (1, 152, 165) |

`ChangeCpuInfoColor(int r,int g,int b)`（`6012-6021`）迴圈 0..11 對 `MaterialCard3.Controls["cpu"+i+"Data"].ForeColor` 設 `Color.FromArgb(r,g,b)`。

### 9.6 完整設定 key（`MySettings.cs`）

原版用 .NET `ApplicationSettingsBase` 的 User-scoped properties；沒有自訂 JSON/INI。下列 key 名即程式內屬性名稱；`MySettings.cs:53-291`。類型、預設與用途：

| key | 類型 | 預設 | 讀取 | 寫入 | 用途 |
|---|---|---|---|---|---|
| `clearI` | bool | False | Tab9 進入 5025；終端執行 6411 | 6425-6436 | 終端執行後清空輸入 |
| `clearO` | bool | False | Tab9 進入 5026；終端執行 6394 | 6438-6449 | 終端執行前清空輸出 |
| `miSafeDebug` | bool | False | GetDeviceData 4915 | 4925 | 小米 USB 安全提示只顯示一次 |
| `allowDowngrade` | bool | False | Tab9 進入 5023 | 6362-6373；install 5277 | 安裝加 `-r -d` |
| `pushFilePath` | string | `/sdcard/` | Tab9 進入 5024；SendFile 5331 | 6375-6379 | 推檔手機端目錄 |
| `assHelp` | bool | False | Scripts 進入 5002 | 5006 | 初次腳本教學只顯示一次 |
| `showInfo` | bool | True | 僅 `config.cs` 的 legacy 表單 | legacy 表單 | Main 完全不讀；無作用 |
| `autoFill` | bool | True | Apps 進入 4949 | 6460-6477 | 自動跟隨前景套件 |
| `DThemeNum` | int | 3 | Main_Load 4745 | SwitchTheme 5970…6002 | 主題 1–5 |
| `StartPageIndex` | int | 0 | Main_Load 4735 | SaveDefPage 6383 | 啟動分頁 index（0–7 可由 UI 選） |
| `PushToPcDel` | bool | False | Tab9 進入 5028；SCBtn 6214 | PushToPc 6489-6490、PushToPcDel 6493-6503 | 截屏推送後刪除手機端檔案 |
| `PushToPc` | bool | False | Tab9 進入 5027；SCBtn 6209 | 6479-6491 | 截屏自動 pull 到電腦 |
| `ShowAndroid10` | bool | True | Tab3 進入 4975 | 4978 | Android >10 警告只顯示一次 |
| `showAlwaysFreeDiag` | bool | True | TimerDiag 6707 | 6712 | 免費防倒賣提示只顯示一次 |
| `freshCpuSpeed` | int | 1000 | Main_Load 4693（建構子） | 6755 | CPU 輪詢週期（ms）；實際 sleep = ×0.9 |
| `windowOpc` | double | 1.0 | Main 建構子 4691 | 6782-6810 | 透明度（無 UI 可達、無套用） |

補充：

- `AutoSaveSettings`（`MySettings.cs:293-300`）在 `MyApplication.Shutdown` 時，若 `SaveMySettingsOnExit=true`（`MyApplication.cs:31`）就 `MySettingsProperty.Settings.Save()`；因此即使 `PushToPc`/`PushToPcDel` 沒顯式 Save，也會在正常退出時存檔。
- `Main_Load` 會依 `DThemeNum` 套用初始主題（4745-4772）；`DThemeNum` 的其他值不改主題。
- 原版沒有「深色模式」、ADB 路徑設定；這些是 Rust 新增。
- `config.cs` 是另一個 legacy「软件设置」表單（UI：`ADB终端` ClearInput/ClearOutput、`软件管理` 允許降級安裝、`发送文件：手机端接收路径`、`主界面右侧显示手机信息`，TextBox1 預設 `/sdcard/`）。**Main 從未開啟 `MyProject.Forms.config`**；其中 `showInfo` 亦未被 Main 使用。主設定頁才是實際入口。
- 原版沒有序列化自訂 schema；`ApplicationSettingsBase` 會產生每個使用者的 `user.config` XML。工程上可等價映射為 Rust JSON，但若要做舊設定匯入，需以上述 key 與型別為準。

建議的 Rust 對等 JSON（非原版檔案格式；可在現有 `adb_path`、`dark_mode` 之外逐步加欄位，全部給預設值）：

```json
{
  "adb_path": "",
  "dark_mode": true,
  "start_page_index": 0,
  "fresh_cpu_speed": 1000,
  "allow_downgrade": false,
  "push_file_path": "/sdcard/",
  "auto_fill": true,
  "clear_input": false,
  "clear_output": false,
  "screenshot_push_to_pc": false,
  "screenshot_delete_after_push": false,
  "theme": 3,
  "show_android10_warning": true,
  "show_free_notice": true,
  "miui_notice_shown": false,
  "script_help_shown": false,
  "window_opacity": 1.0
}
```

`showInfo` 只屬於未開啟的 legacy `config` 表單，可不必放進 Rust schema，或保留為未使用欄位。

### 9.7 Rust 版對照

| 功能 | 狀態 | 說明 |
|---|---|---|
| ADB 路徑設定、深色/淺色主題、設定檔路徑顯示 | Rust 版目前有 | Rust 專屬功能；原版無 |
| 設定持久化 | Rust 版行為不同 | Rust `%APPDATA%\GaojiToolkitRust\config.json`（`src/ui.rs:53-77`）只有 `adb_path`、`dark_mode`；原版 16 個 ApplicationSettings 使用者設定 |
| 預設啟動頁（DSPI）與保存 | Rust 版缺 | 原版有 8 個可選分頁 |
| CPU 頻率刷新間隔設定（含 <1000 警告） | Rust 版缺 | Rust 無 CPU 常駐輪詢，故也不需要；若 1:1 要恢復輪詢 |
| 截屏自動推送到電腦、推送後刪除手機端截屏 | Rust 版缺 | Rust 截屏固定 `exec-out` 存本機，無手機端清理 |
| 推檔手機端目錄設定 | Rust 版缺 | Rust 無推檔功能 |
| 允許降級安裝設定 | Rust 版缺 | Rust `install -r` 固定 |
| 終端自動清空輸入/輸出 | Rust 版缺 | Rust 無 |
| 主題配色循環（5 組） | Rust 版缺 | Rust 僅深/淺色，無原版五色主題 |
| 視窗透明度（原版已隱藏且未套用） | Rust 版缺 | 死功能，不建議投入 |
| 原版 legacy `config` 表單 | Rust 版缺 | 未被 Main 開啟，非使用者可見 |

---

## 10. TabPage8 — 关于（SelectedIndex 9）

### 10.1 UI 控件

| 控件 | 類型 | 資源文字 | 備註 |
|---|---|---|---|
| `TabPage8` | TabPage | `关于` | 無載入邏輯 |
| `MaterialLabel41` | MaterialLabel | `开发者` | |
| `MaterialLabel43` | MaterialLabel | `免责声明` | |
| `MaterialLabel44` | MaterialLabel | `软件官网` | |
| `MaterialLabel45` | MaterialLabel | `版本` | |
| `MaterialLabel42` | MaterialLabel | `Main：11.0.0` | |
| `MaterialLabel46` | MaterialLabel | `ADB：1.0.41(35.0.2-12147458)` | |
| `MaterialLabel47` | MaterialLabel | `.NET：4.7` | |
| `MaterialLabel48` | MaterialLabel | `MaterialSkin2：2.3.1` | |
| `MaterialLabel49` | MaterialLabel | `本工具为全安卓通用软件。使用本工具则代表您有一定玩机知识储备。\n若盲目操作导致无法开机或丢失数据则后果自负，作者不承担任何责任！` | 免責聲明 |
| `MaterialLabel50` | MaterialLabel | `本工具永久免费。如果您通过购买获得，请立即申请退款并差评!` | |
| `MaterialLabel51` | MaterialLabel | `© 2017 - 2025 @CzJam. All Rights Reserved` | |
| `MaterialCard11` | MaterialCard | 無文字 | 版本資訊卡 |
| `MaterialCard12` | MaterialCard | 無文字 | 免責卡 |
| `Label50` | Label | 無 Text 資源 | 空白/圖示控件，無事件 |
| `MaterialLabel52` | MaterialLabel | `小红书@晨钟酱` | 可點擊開連結 |
| `Label48` | MaterialLabel | `B站@晨钟酱Official` | 可點擊 |
| `Label53` | MaterialLabel | `酷安@晨钟酱` | 可點擊 |
| `Label55` | MaterialLabel | `抖音@晨钟酱` | 可點擊 |
| `Label57` | MaterialLabel | `jamcz.com` | 可點擊 |
| `Label59` | MaterialLabel | `Github@CzJam` | 可點擊 |
| `Label60` | MaterialLabel | `微博@晨钟酱CzJam` | 可點擊 |
| `MaterialCard15` | MaterialCard | 無文字 | 官網卡 |
| `MaterialCard14` | MaterialCard | 無文字 | 社交連結卡 |
| `MaterialButton10` | MaterialButton | `@晨钟酱` | **未綁事件** |

### 10.2 事件與連結

| 控件 / 方法 | 行號 | 開啟 URL |
|---|---|---|
| `Label48_Click`（B站） | 6679-6682 | `https://space.bilibili.com/251013709` |
| `Label53_Click`（酷安） | 6684-6687 | `http://www.coolapk.com/u/630380` |
| `Label55_Click`（抖音） | 6689-6692 | `https://www.douyin.com/user/MS4wLjABAAAA53ZDX2EZzNKbvqMlHq6kEPwqr7WBTrfLhvCv3gL4w8A` |
| `Label57_Click`（官網） | 6929-6932 | `https://www.jamcz.com/` |
| `Label59_Click`（GitHub） | 6934-6937 | `https://github.com/CzJam` |
| `Label60_Click`（微博） | 6939-6942 | `https://weibo.com/u/7439705682` |
| `MaterialLabel52_Click`（小紅書） | 6911-6914 | `https://www.xiaohongshu.com/user/profile/65128621000000002402e53f` |
| `Label58_Click_1`（未接線） | 6761-6764 | `https://space.bilibili.com/251013709` |
| `MaterialButton9_Click`（未對應控件） | 6451-6454 | `https://www.jamcz.com/joingroup/` |
| `Label61_Click`（未接線、無控件） | 6698-6700 | 空方法，無對應控件 |
| `MaterialButton10`（@晨钟酱） | 無事件 | 無作用 |

所有 `JumpWeb` 都只開系統瀏覽器，不檢查成功。

### 10.3 Rust 版對照

| 功能 | 狀態 | 說明 |
|---|---|---|
| 關於頁、Rust 版本、MIT、專案網址、功能清單 | Rust 版目前有 | Rust `ui_about`（`src/ui.rs:2157-2179`） |
| 原版四項版本資訊（Main/ADB/.NET/MaterialSkin2） | Rust 版缺 | Rust 只顯示自身 Cargo 版本 |
| 原版免責聲明、永久免費宣告、版權列 | Rust 版缺 | Rust 有自己說明文字，但非原版文案 |
| 官網、B站、酷安、抖音、微博、GitHub、小紅書七個連結 | Rust 版缺 | 原版可點擊文字；Rust 只有專案 GitHub |
| 微信/QQ 群等 `MaterialButton9_Click` 未掛載連結 | Rust 版缺 | 非可觸達功能 |
| 原版 `@晨钟酱` 按鈕 | Rust 版缺 | 原版未綁事件、無作用 |

---

## 11. 事件方法索引、未接線與空實作

> 以下方法名稱皆為 `Main.cs` 的實際識別字；前文已按控件描述行為。本節確保「所有事件處理函式」都有明確落點，並區分可達功能、空處理、未接線與死控件。

### 11.1 事件 / 輔助方法索引

- **全域 / 啟動**
  - `Main_Load` 4699-4774；`GetDeviceData` 4776-4928（輔助）；`Main_Load2` 4930-4934；`TabControl1_SelectedIndexChanged` 4936-5036。
  - `Dispose(bool)` 7141-7154（釋放 Designer 元件）。
  - `TimerDiag_Tick` 6702-6716；`CpuFresher` 6718-6746（背景執行緒）。
  - `SetADBPara` 5038-5050；`ReadAct` 5098-5119；`GetBatInfo` 5121-5137；`GetBatSpecInfo` 5140-5158。
- **主頁**
  - `ConnDevice_SelectedIndexChanged` 7002-7016；`RefreshDevices_Click` 7018-7032；`LANDebug_Click` 6641-6651；`RunLABADB` 6653-6669（輔助）。
  - `RebootBtn_Click` 6226-6233；`FBBtn_Click` 6235-6242；`RecBtn_Click` 6244-6251；`FBDBtn_Click` 6920-6927；`EDLBtn_Click` 7034-7041；`PowerBtn_Click` 6261-6268。
  - `cpu0Data_Click`…`cpu11Data_Click` 6812-6870；`ShowFreqTable` 7119-7138（輔助）；`ChangeCpuInfoColor` 6012-6021（輔助）。
- **軟體管理**
  - `GetApkExist` 5224-5232（輔助）；`MaterialButton2_Click` 5234-5244（EnablePkg）；`InsPkg_Click` 5246-5262；`InstallApk` 5264-5298；`SedFile_Click` 5300-5315；`SendFile` 5317-5350。
  - `BanPkg_Click` 5352-5370；`WipeApk_Click` 5372-5384；`KeepDataApk_Click` 5386-5404；`UniApk_Click` 5406-5442；`OpenApk_Click` 5444-5454；`FCApk_Click` 5456-5466。
  - `ExtApk_Click` 5468-5478；`ExtApkThread` 5480-5514；`ExtApk2_Click` 5516-5522（EventArgs）與 6766-6768（MouseEventArgs 空）；`InfoApk_Click` 5524-5540。
  - `ChooseAll` → `MaterialSwitch2_CheckedChanged` 5542-5586；`MaterialButton10_Click` 5588-5663（EnableAll）；`DisableAll_Click` 5665-5740；`PhbUniApk_Click` 6523-6620；`AutoFillPkg_CheckedChanged` 6460-6477；`LogInfo` → `MaterialButton11_Click` 6505-6517。
- **顯示控制**
  - `GetDens` 5160-5184；`GetReso` 5186-5212；`GetDensDP` 5214-5217；`GetDensDPI` 5219-5222（皆輔助）。
  - `ChangeDens` → `MaterialButton4_Click` 5742-5757；`ChangeReso_Click` 5759-5763；`RestoreDens_Click` 5765-5769；`RestoreReso_Click` 5771-5775；`DensType_SelectedIndexChanged` 5777-5780。
  - `HomeBtn_Click` 6145-6149；`MulBtn_Click` 6151-6155；`BackBtn_Click` 6157-6161；`LSBtn_Clic1k` 6163-6176；`LSBtn_Click` 6178-6180（空）；`MuteBtn_Click` 6182-6186；`VolPBtn_Click` 6188-6192；`VolMBtn_Click` 6194-6198；`SCBtn_Click` 6200-6224。
- **系統界面**
  - `HideStaIco_Click` 5782-5814；`IconMargin_SelectedIndexChanged` 5816-5857；`Killx_Click` 5859-5866；`StaIconNum2_SelectedIndexChanged` 5868-5914；`HideNav_Click` 5916-5927；`HideSta_Click` 5929-5940；`HideBoth_Click` 5942-5953；`ReBoth_Click` 5955-5959。
- **電池管理**
  - `SetNoCharge_CheckedChanged` 6023-6038；`SetWirelessCharge_CheckedChanged` 6040-6055；`RestoreBat_Click` 6057-6061；`ChangeBatPer_Click` 6063-6070；`ChangeBatVol_Click` 6072-6085；`SetUSBCharge_CheckedChanged` 6328-6343；`SetACCharge_CheckedChanged` 6345-6360。
  - `TimerBat_Tick` 6295-6326；`RecordTemp_CheckedChanged` 6880-6909；`BatStaStart_Click` 6944-7000；`Label36_Click` 6622-6634。
- **無級調節**
  - `GetFontInfo` 5052-5069；`GetAniSpeed` 5071-5096（輔助）。
  - `SysFontSlider_Scroll` 6087-6090；`SysFontSlider_Click2` 6092-6097；`WinAnmiSlider_Click` 6099-6102；`WinAnmiSlider_Click2` 6114-6119；`DuraAnmiSlider_Click` 6104-6107；`DuraAnmiSlider_Click2` 6121-6126；`ProgAnmiSlider_Click` 6109-6112；`ProgAnmiSlider_Click2` 6128-6133；`MaterialButton4_Click_1` 6135-6143（AutoLockScreen）。
  - `WinAnmiSlider_Click_1` 6770-6772、`WinAnmiSlider_Click(MouseEventArgs)` 6774-6776、`WinAnmiSlider_Click2(MouseEventArgs)` 6778-6780（皆空，實際被 Mouse 事件選中）。
- **控機腳本**
  - `FileBat_SelectedIndexChanged` 7084-7107；`NewScript_Click` 7109-7112；`ReFS_Click` 7114-7117；`SAR_Click` 6253-6259。
  - `TouchSimu_Click` 6270-6273；`ScriptSimu_Click` 6275-6278；`BtnSimu_Click` 6280-6283；`SysSimu_Click` 6285-6288；`SoftSimu_Click` 6290-6293（開啟子表單）。
- **ADB 終端**
  - `commandText_Click` 6388-6416；`resultArea_TextChanged` 6418-6423；`ClearInput_CheckedChanged` 6425-6436；`ClearOutput_CheckedChanged` 6438-6449。
- **軟體設定**
  - `SwitchTheme` → `MaterialButton2_Click_1` 5961-6010；`MaterialSwitch1_CheckedChanged` 6362-6373（AllowDg）；`MaterialButton6_Click` 6375-6379（SavaPath）；`SaveDefPage_Click` 6381-6386；`PushToPc_CheckedChanged` 6479-6491；`PushToPcDel_CheckedChanged` 6493-6503；`FreshSpeedbtn_Click` 6748-6759；`ChangeOpa_Click_1` 6782-6795；`ChangeOpaMinus_Click` 6797-6810；`DSPI_SelectedIndexChanged` 7043-7078。
- **關於**
  - `Label48_Click` 6679-6682；`Label53_Click` 6684-6687；`Label55_Click` 6689-6692；`MaterialLabel52_Click` 6911-6914；`Label57_Click` 6929-6932；`Label59_Click` 6934-6937；`Label60_Click` 6939-6942。

### 11.2 空處理、未接線、不可達

#### 空處理（事件有接線但方法 body 為空）

| 方法 | 行號 | 備註 |
|---|---|---|
| `TabPage1_Click` | 6876-6878 | Tab 點擊 |
| `TabPage2_Click` | 6456-6458 | Tab 點擊 |
| `TabPage4_Click` | 6636-6638 | Tab 點擊 |
| `TabPage6_Click` | 7080-7082 | Tab 點擊 |
| `TabPage10_Click` | 6519-6521 | Tab 點擊 |
| `LSBtn_Click` | 6178-6180 | 點擊（實際動作在 MouseUp） |
| `BackBtn_Click_1` | 6694-6696 | 額外 Click 綁定 |
| `cpu0Data_Click_1` | 6916-6918 | 重複點擊綁定 |
| `ExtApk2_Click(object, MouseEventArgs)` | 6766-6768 | **MouseWheel 實際選中的空重載，使一鍵還原系統套件不可達** |
| `WinAnmiSlider_Click_1` | 6770-6772 | Window 動畫 Click |
| `WinAnmiSlider_Click(object, MouseEventArgs)` | 6774-6776 | MouseMove 實際選中的空重載 |
| `WinAnmiSlider_Click2(object, MouseEventArgs)` | 6778-6780 | MouseUp 實際選中的空重載 |

#### 未接線 / 無對應控件

| 方法 | 行號 | 說明 |
|---|---|---|
| `MaterialButton9_Click` | 6451-6454 | 開 `https://www.jamcz.com/joingroup/`；Main 沒有名為 `MaterialButton9` 的控件/接線 |
| `Label58_Click_1` | 6761-6764 | 開 B 站作者空間；沒有接線 |
| `Label61_Click` | 6698-6700 | 空方法；Main 沒有名為 `Label61` 的控件/接線 |
| `ConnText_Click` | 6671-6673 | 空方法；`ConnText` 未綁 Click |
| `Label15_Click` | 6675-6677 | 空方法；`Label15` 未綁 Click |
| `TouchSimu_Click_1` | 6872-6874 | 空方法；`TouchSimu` 只綁 `TouchSimu_Click` |
| `ExtApk2_Click(object, EventArgs)` | 5516-5522 | 還原系統套件的真正邏輯；被 MouseEventArgs 重載遮蔽，UI 不可達 |
| `MaterialButton3`（控件） | 無事件 | 「沉浸状态栏」死按鈕 |
| `MaterialButton5`（控件） | 無事件 | 「重启(Reboot)」死按鈕 |
| `MaterialButton1`（控件） | 無事件 | TabPage2 重複的「禁用」 |
| `MaterialButton12`（控件） | 無事件 | 電池頁「启动」 |
| `MaterialButton14`（控件） | 無事件 | 控機腳本頁「保存并运行」 |
| `MaterialComboBox1`（控件） | 無事件 | TabPage4 重複單位下拉 |
| `MaterialButton4`（TabPage5 控件） | 無事件 | 「修改」孤立按鈕；實際按鈕名為 `AutoLockScreen` |
| `MaterialButton11`（TabPage10 控件） | 無事件 | 電池卡片內的空白按鈕 |
| `ExPkg`（控件） | 無事件 | 原版沉浸功能沒有讀它 |
| `MaterialButton10`（TabPage8 控件） | 無事件 | `@晨钟酱` |
| `Label50`（TabPage8 控件） | 無事件 | 無文字/無作用 |
| `ChangeOpaPlus`、`ChangeOpaMinus`、`MaterialLabel39`、`Label54` | 隱藏 / 死功能 | 見設定頁；`windowOpc` 也從未套用到表單 |

### 11.3 命名易混淆的 handler

| handler 名稱 | 實際控制項 | 容易誤認 |
|---|---|---|
| `MaterialButton2_Click` | `EnablePkg`（啟用套件） | 不是某個名為 MaterialButton2 的可見按鈕 |
| `MaterialButton4_Click` | `ChangeDens`（改密度） | 不是 TabPage5 的 `MaterialButton4` |
| `MaterialButton4_Click_1` | `AutoLockScreen`（鎖屏時間） | 不是密度修改 |
| `MaterialButton6_Click` | `SavaPath`（儲存推送路徑） | 不是其他 MaterialButton6 |
| `MaterialButton10_Click` | `EnableAll`（Google 批次啟用） | About 的 `MaterialButton10` 是另一個未綁控件 |
| `MaterialButton11_Click` | `LogInfo`（看操作記錄） | TabPage10 的 `MaterialButton11` 是死控件 |
| `MaterialButton2_Click_1` | `SwitchTheme`（主題） | 與套件啟用 handler 同名主體 |
| `MaterialSwitch1_CheckedChanged` | `AllowDg`（允許降級） | — |

### 11.4 所有已確認的「原版 bug / 特殊行為」清單（供 1:1 決策）

1. `Window` 動畫滑桿因 `MouseEventArgs` 空重載，原版 UI 不會套用 `window_animation_scale`（§6.3）。
2. `ExtApk` 的 MouseWheel 空重載使 `install-existing` 一鍵還原不可達（§2.3）。
3. 沉浸模式讀 TabPage2 的 `pkg`，不讀本頁 `ExPkg`（§4.6）。
4. 自動統計 `BatStaStart` 啟動/停止用全域 `n` 奇偶，會和 `TimerDiag` 每秒遞增、Scripts 分頁重設、小米提示 `n=3` 互相干擾（§5.5）。
5. 自動統計選 `60s` 實際 Interval 為 30000 ms（§5.5）。
6. `RecordTemp` 的 `adb shell am start ...` 與功率讀取命令未帶 `-s`，在多裝置時可能操作到錯誤裝置並要求無線 serial 含 `:`（§5.5）。
7. `SysSimu` 發送字元、`TouchSimuCtl.SaveSwipe` 的「自動延時」錯看 TabPage3「显秒」`CheckBox1`，不是 `AutoDelay`（§7.4）。
8. `GetAniSpeed` 的命令重複 `-s <serial>`（仍可用）。
9. `ShowFreqTable` 可用頻率表漏最後一項（§1.2）。
10. `GetAppInfo` 的欄位拼接依賴 `dumpsys package` 格式（Android 版本差異可能造成例外）（§2.3）。
11. `PushToPc` / `PushToPcDel` 未顯式 Save（依賴關機 AutoSave）（§9.3）；設定頁某些開關不即時儲存。
12. `windowOpc` 有設定與隱藏按鈕，但從未 `Form.Opacity=opa`（§9.6）。
13. 截屏、APK 提取、套件操作都有「不看結果就 SnackBar」或只用字串包含判斷，錯誤回饋不完整。
14. 原版核心是 `cmd.exe /c`，所有管路/重新導向在 Windows 端；Rust 直接 adb 後不可照抄命令字串中的 `| findstr` 到裝置端。

---

## 12. 缺口優先清單（按使用者可見價值排序）

> 排序原則：先補原版主流程中「使用者每天會用、且 Rust 完全沒有入口」者；再補有入口但流程/命令不一致者；最後才是資訊性、一次性提示與死碼。P0 內亦按價值排列。

### P0（核心流程，建議先做）

| 優先 | 缺口 | 使用者可見價值 / 需要的規格 | 對應章節 |
|---:|---|---|---|
| P0-1 | 控機腳本從「多行 shell」改成原版「`.bat` 腳本檔案 + 存檔執行」模型；補 `Script\*.bat` 清單、新建模板、覆蓋存檔、`Process.Start` 執行 | 原版整個分頁是此模型；Rust 目前不能載入/保存原版 `.bat`，也不能把五個生成器的片段落成檔案 | §7.1-7.3 |
| P0-2 | 電池自動統計：`BatStaStart` + `TimerBat` + CSV 文字框 + 取樣選單；`powerdumper` 安裝檢查、無線限制、啟動 App、功率第四欄 | 原版電池頁主要賣點；目前 Rust 完全沒有長時間統計能力 | §5.5 |
| P0-3 | 電池四種模擬開關（AC/USB/無線/非充電）與互斥 reset | Rust 只能改 level/temp，無法模擬充電狀態；這是原版電池頁最直接的日常功能 | §5.3 |
| P0-4 | 軟體管理 Google 套件 18 項批次（全選、逐項 `pm enable` / `pm disable-user`） | 原版一大區塊；Rust 完全缺，且需精確 package 對照 | §2.8 |
| P0-5 | 安裝/推送流程：APK 多選檔案對話框、`allowDowngrade` 的 `-r -d`、SDK>33 的 `--bypass-low-target-sdk-block`、逐檔結果與 `Log\file.txt`；推檔 `push` + `pushFilePath`；操作記錄 `history.txt` | Rust 目前只能輸入單一路徑安裝，無降級、無多檔、無推檔、無歷史；對原版使用者是高頻流程 | §2.4、§2.7、§2.9 |
| P0-6 | 前景套件/Activity 每秒讀取 + AutoFillPkg（`pkg2`/`act`/`pkg` 連動） | 原版軟體管理的核心操作方式是「打開要操作的 App → 自動填入」；Rust 只能從清單選，操作流程不同 | §2.2 |
| P0-7 | 無線 ADB（`adb tcpip 5555` → `adb connect <手機IP>` → 重新整理/斷開） | 原版首頁核心裝置連線方式；Rust 目前只能被動選已連線裝置，不能從 USB 切換無線 | §1.2 |
| P0-8 | 安裝/推送的逐檔「總數/成功/失敗」摘要與可查看 log；補基本 `Log\` 目錄建立，避免原版因目錄不存在直接例外 | 影響 P0-5 與日常回饋完整度；Rust 的單一操作鎖定可保留，但需補齊輸出 | §2.4、§2.7 |

### P1（主要功能已存在，但缺原版關鍵選項或行為不同）

| 優先 | 缺口 | 使用者可見價值 / 需要的規格 | 對應章節 |
|---:|---|---|---|
| P1-1 | 無級調節獨立分頁與滑桿（0.04 步進、0–4x、MouseUp 即套用）；鎖屏秒數輸入 ×1000；字體/動畫上限與拖曳行為 | Rust 已有功能但分散、範圍較窄、需按「套用」；原版是拖放即時生效；若要 1:1 需決定是否重現 Window 動畫壞掉的 bug（建議修正但標註） | §6 |
| P1-2 | 首頁資訊補齊：ODM 機型代號、主板 ID、`/proc/cpuinfo Hardware` fallback、內核版本、開機時間、UFS/eMMC；Fastbootd 重啟 | 原版首頁一次看的完整硬體資訊；Rust 目前只有概要 | §1.2、§1.3 |
| P1-3 | 軟體管理進階：保留資料卸載 `-k`、系統套件三警告流程、卸載鎖 `service call`、`InfoApk` 版本欄位、APK 版本命名/預設 `ApkExt` 目錄、`install-existing` 還原（原版為死碼，可考量修復） | 重度玩機使用者常用；Rust 目前只有一般卸載與基本提取 | §2.3-2.6 |
| P1-4 | 顯示控制：密度 `dp` 單位與 `round(width*160/dp)`、最小寬度 dp 即時顯示；專用按鍵列（鎖屏、長按電源菜單、`keyevent 164` 靜音）；截屏改手機端 `/sdcard/<time>.png` + 可選 pull/刪除 + 右鍵開 `Screenshots` | 原版顯示頁與 Rust 的「截圖」分頁差異大；dp 模式與長按電源是 Rust 完全沒有的 | §3 |
| P1-5 | 設定項：預設啟動頁（8 頁）、CPU 刷新間隔與 <1000 警告、截屏推送/刪除、允許降級、推送路徑、終端清空輸入/輸出、五組主題循環 | 這些設定控制 P0 流程；Rust 目前沒有，補上可讓使用者恢復原版工作流 | §9 |
| P1-6 | ADB 終端支援完整 `adb ...` 命令字串（不只 shell）、`--user 0` 警告、`clearI`/`clearO`、`[SED]/[RTN]` 輸出、進入頁顯示 ADB/FASTBOOT 模式 | 原版終端可以執行所有 adb 子命令；Rust 只能 shell，是能力缺口 | §8 |
| P1-7 | 系統界面細節：保留 Rust 已修正的獨立沉浸輸入（不要複製原版 `pkg` bug）、補 `Killx` 完成提示、Android >10 警告、`StaIconNum2`/`IconMargin` 的「選擇即套用」或等價一鍵操作 | 多為體驗與相容性差異；Rust 功能大致已有，非首要但可拉近操作習慣 | §4 |
| P1-8 | 腳本子表單五個生成器（就算先不改 `.bat` 執行模型，也可先做到「產生片段」）及一鍵「發送文字」、`pointer_location` 顯示/隱藏 | 原版腳本頁附帶工具價值高；可作為 P0-1 的第二階段 | §7.4 |

### P2（資訊性、一次性、死碼與相容性）

| 優先 | 缺口 | 說明 | 對應章節 |
|---:|---|---|---|
| P2-1 | 關於頁完整版本、免責聲明、永久免費宣告、版權列與七個作者連結 | 資訊性；不影響 ADB 功能 | §10 |
| P2-2 | 首次教學影片（`assHelp`）、永久免費提示（`showAlwaysFreeDiag`）、小米 USB 安全提示（`miSafeDebug`） | 原版有一次性提示並開外部網站；是否要照搬屬產品決策 | §0.4、§1.2、§7.2 |
| P2-3 | 系統界面 Android >10 警告、Killx 操作完成對話框 | 已是次要 UX；Rust 目前只顯示狀態列 | §4.2、§4.5 |
| P2-4 | 原版死控件/死 handler（`ComboBox1`、`MaterialButton5`、`MaterialButton3`、`MaterialButton12`、`MaterialButton14`、`MaterialComboBox1`、tab5 的 `MaterialButton4`、`MaterialButton9_Click`、`Label58_Click_1` 等） | 無使用者價值，不建議耗成本復刻；保留 Rust 較乾淨的 UI 即可 | §11 |
| P2-5 | 視窗透明度（`windowOpc`、隱藏 +/- 按鈕） | 原版 UI 隱藏且從未套用，屬死功能 | §9.6 |
| P2-6 | 舊 `config` 表單與 `showInfo` | 未被 Main 開啟，原版使用者也碰不到 | §9.6 |
| P2-7 | 原版 bug 的刻意復刻決策：`n` 奇偶、60s→30s、子表單誤看 CheckBox1、無 `-s` 的 powerdumper、Window 滑桿空重載 | 若目標是「操作相容」而非「完全重現缺陷」，應修復並在 changelog 說明；若嚴格 1:1，至少需把這幾項列為已知差異 | §11.4 |

---

## 13. 實作驗收建議（給工程師）

1. **先做 P0-5 與 P0-6 的共通底層**：套件路徑、`allowDowngrade`/`over14` 狀態、`Log\` 檔案與 `ReadAct` 前景查詢，會同時支撐 P0-1/P0-4/P1-3。
2. **電池 P0-2/3 分兩層**：先做 UI 狀態機與 `TimerBat` 的排程/CSV，再接 `powerdumper` 的 App 檢查與第四欄；原版的 `n` 奇偶 bug 建議用獨立 `stats_running` 狀態取代，並在測試註明「修正原版缺陷」。
3. **腳本 P0-1 若要完全相容 `.bat`**：需要 Windows 端 `Script\` 目錄、檔案列表、UTF-8 模板、`Process.Start`；若 Rust 想保留直接非同步執行，應另開「原版腳本檔」模式，避免破壞目前 shell 腳本流程。
4. **不要無條件複製所有原版命令**：Rust 直呼 adb 時，原版 `| findstr` 與 `2>>` 是 Windows cmd 語法；需在 Rust 端過濾輸出與寫 log。
5. **外觀路徑**：原版 `ApkExt\`、`Screenshots\`、`Script\` 都以 `Application.StartupPath` 為基準；`Log\history.txt`、`Log\file.txt` 是相對程式工作目錄（正常由 exe 目錄啟動時等同 exe 目錄）。Rust 現有 `exports\`、`screenshots\screenshot.png` 需決定是否提供相容目錄與檔名。

---

*文件結束。以上行號以反編譯原始碼為準；若 `_re/src` 更新，請重新以行號掃描。*
