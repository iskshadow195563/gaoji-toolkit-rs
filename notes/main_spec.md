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
- 原版把多個事件放在 `Thread` 中同步跑 adb，並以 `Control.CheckForIllegalCrossThreadCalls=false` 直接改 UI；`ReadAct`、`GetBatInfo`、`CpuFresher` 均是離開分頁才停止的迴圈（`CpuFresher` 永不停止）。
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
| `cpu0Data`…`cpu11Data` | MaterialLabel ×12 | 初始 `Loading...` | 動態 `CPU n: <MHz>`；點擊看可用頻率表 |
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
7. `defPage = StartPageIndex`；`DSPI.StartIndex=defPage`；`MaterialTabControl1.SelectedIndex=defPage`。若 `defPage==0`，啟動 `new Thread(GetDeviceData).Start()`。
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
- ABI：`dumpsys package <pkg> | findstr "primaryCpuAbi"` 去掉第一個空白與所有 CRLF。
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

`<op>` 原碼包含尾端對齊空白（例如 `启用      `、`禁用      `、`卸载      `、`运行      `、`卸载(保留数据)`、`卸载(系统软件)`、`强行停止`、`清除数据`）。`LogInfo` 只開檔，不清空；檔案不存在時拋例外，顯示「没有任何操作记录！」。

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
| 前景套件/Activity 每秒讀取、自動填充 | Rust 版缺 | 原版 `dumpsys window | findstr mCurrentFocus` 每秒 2 次 |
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
