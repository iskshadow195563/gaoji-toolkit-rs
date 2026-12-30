# 搞機工具箱 Rust 版：原版輔助表單與「控機腳本」分頁 1:1 規格盤點

> **盤點範圍**：只讀反編譯原始碼與資源，不改任何 Rust `src/`、`tests/` 或原版檔案。
> **原版路徑**：`D:\DeepSeek_harness_Workplace\gaoji-toolbox\_re\src\`
> **Rust 專案**：`D:\DeepSeek_harness_Workplace\gaoji-toolkit-rs\`（本次盤點快照版本 `Cargo.toml` 0.3.1）
> **基準**：下列行號皆為當前 `_re/src` 反編譯快照的行號。Markdown 內容以繁體中文撰寫；C# 識別字、命令、檔名、按鈕文字保留原版原文（按鈕文字多為簡體）。
> **重要約定**：
> - 本文命令模板中的 `<dev>` 是 `Main.ConnDevice.Text`（主介面裝置下拉框目前選中的序列號）；`<pkg>`、`<x>`、`<y>`、`<ms>`、`<n>` 等為使用者輸入。
> - C# 原始碼與產生的 `.bat` 都使用 Windows CRLF（`\r\n`）。本文以 `\r\n` 書寫模板，實際字串中的空格也照原樣保留（例如 `keyevent 3 ` 的尾隨空格、`goto  ` 的兩個空格）。
> - 原版不驗證多數輸入；規格同時記錄「原版行為／原版 bug」，以便決定 1:1 復刻或修正。

---

## 0. 來源、資源與讀法

### 0.1 主要檔案

| 檔案 | 角色 |
|---|---|
| `搞机工具箱\Main.cs`（10112 行） | 主視窗；`TabPage6`「控机脚本」、`FileBat`、`BatScript`、`AutoDelay`、`SAR`、`NewScript`、`ReFS`、`ScriptSimu`、`SysSimu`、`SoftSimu`、`BtnSimu`、`TouchSimu` |
| `搞机工具箱\newScriptFile2Gen.cs` | 「新建脚本」對話框；產生 `.bat` 模板檔 |
| `搞机工具箱\keySimu2Gen.cs` | 「按键模拟」對話框；按鍵/截屏片段插入 `BatScript` |
| `搞机工具箱\runCtl2Gen.cs` | 「运行控制」對話框；延時塊與 for 迴圈骨架 |
| `搞机工具箱\softSimu2Gen.cs` | 「软件控制」對話框；啟動/啟動活動/強停/卸載片段 |
| `搞机工具箱\sysCtl2Gen.cs` | 「系统控制」對話框；關機/重啟/Recovery/Fastboot/`input text` 片段 |
| `搞机工具箱\TouchSimuCtl.cs` | 「触摸模拟」對話框；點擊/長按/滑動片段與指針位置開關 |
| `搞机工具箱\LongMsgBox.cs` | 「提示」通用長訊息彈窗（無輸入） |
| `搞机工具箱\config.cs` | 「软件设置」表單（反編譯源碼中沒有被開啟的呼叫；主介面 TabPage9 有等價設定） |
| `搞机工具箱\runCmd.cs` | 靜態輔助類：`SC()`、`CheckConnection()`、`Msgbox2()`、`SnackBar()`、`InputKeyevent()` 等 |
| `搞机工具箱.Main.resx` | 主視窗控制項文字/圖片資源；TabPage6 標籤、按鈕文字都在這裡（控制項屬性由 `Main.cs` 的 `resources.ApplyResources` 套用） |
| `搞机工具箱.<表單>.resx` | **只含 `$this.Icon`**；`config.resx` 另含 `Button1.Image`。輔助表單的 `Text`／`Hint`／按鈕文字都寫在 `.cs` 的 `InitializeComponent()` 裡，不在 `.resx` |
| `搞机工具箱.My\MySettings.cs` | 使用者設定的名稱、型別、預設值（`ApplicationSettingsBase`） |
| `搞机工具箱.My\MyProject.cs` | `MyProject.Forms.*` 單例（`LongMsgBox`、`TouchSimuCtl`、`runCtl2Gen`、`keySimu2Gen`、`sysCtl2Gen`、`softSimu2Gen`、`newScriptFile2Gen`、`config` 等） |

### 0.2 `.resx` 核對（實際鍵）

以 `grep -o 'data name="[^"]*"'` 掃描目前快照得到：

| resx | 資料鍵 |
|---|---|
| `搞机工具箱.newScriptFile2Gen.resx` | `"$this.Icon"` |
| `搞机工具箱.keySimu2Gen.resx` | `"$this.Icon"` |
| `搞机工具箱.runCtl2Gen.resx` | `"$this.Icon"` |
| `搞机工具箱.softSimu2Gen.resx` | `"$this.Icon"` |
| `搞机工具箱.sysCtl2Gen.resx` | `"$this.Icon"` |
| `搞机工具箱.TouchSimuCtl.resx` | `"$this.Icon"` |
| `搞机工具箱.LongMsgBox.resx` | `"$this.Icon"` |
| `搞机工具箱.config.resx` | `"$this.Icon"`, `"Button1.Image"` |

> 因此，本文件中每個輔助表單的「欄位 Hint／按鈕文字」來源標為 `.cs` 行號；只有 `TabPage6` 與其控件文字來自 `Main.resx`（行號另列於 §3.1）。若閱讀者要找「resx 裡的文字」，答案是：**輔助表單 resx 沒有這類文字**，硬要對應只會找到圖示。

---

## 1. 總體流程與共用語義

### 1.1 原版資料流

```
Main (WinForms, MaterialSkin)
 └─ TabPage6「控机脚本」
     ├─ Card9：FileBat (VB6 FileListBox, Path=<exe>\Script, Pattern=*.bat)
     │          NewScript → newScriptFile2Gen.Show()
     │          ReFS      → FileBat.Refresh()
     ├─ Card8：BatScript (MaterialMultiLineTextBox) ← 載入選取的 .bat 全文
     ├─ Card10：AutoDelay (MaterialSwitch)
     │           ScriptSimu → runCtl2Gen.Show()
     │           SysSimu    → sysCtl2Gen.Show()
     │           SoftSimu   → softSimu2Gen.Show()
     │           BtnSimu    → keySimu2Gen.Show()
     │           TouchSimu  → TouchSimuCtl.Show()
     └─ SAR「保存并运行」
           File.WriteAllText(<exe>\Script\<FileBat.FileName>, BatScript.Text)
           Process.Start(該 .bat)      ← 交給 Windows Shell / cmd.exe

所有輔助表單都直接操作 Main.BatScript.SelectedText；
只有 newScriptFile2Gen 自己寫檔；SAR 才把編輯區寫回檔案並執行。
```

### 1.2 裝置序列號 `ConnDevice`

- `Main.cs:2714`：`internal virtual MaterialComboBox ConnDevice`。
- `Main_Load`（`Main.cs:4731-4734`）把 `adb devices` 的輸出去掉標頭、`device` 字樣後按 Tab 拆成 `ConnDevice.DataSource`，並設為 `DropDownList`（`Main.cs:7558`）。`ConnDevice.Text` 就是目前選中的裝置序號。
- 所有生成器都用 `MyProject.Forms.Main.ConnDevice.Text` 拼接 `adb -s <dev> ...`。
- **例外**：`sysCtl2Gen` 的「恢复模式(Recovery)」「线刷模式(Fastboot)」兩顆按鈕不帶 `-s`（見 §2.5）；`runCmd.InputKeyevent` 也帶 `-s`（`runCmd.cs:45-48`）。

### 1.3 `BatScript.SelectedText` 的插入語義（核心）

- `BatScript` 型別是 `MaterialMultiLineTextBox`（`Main.cs:4293-4294`、`9582`）。反編譯中的用法與 WinForms/RichTextBox 的 `SelectedText` 一致：
  - 以字串**替換目前的選取範圍**；沒有選取範圍時，等於在目前插入點插入。
  - 設定後，選取範圍會折疊到剛插入文字的結尾（Insertion point 移到新文字之後）。
- 載入腳本時，`FileBat_SelectedIndexChanged` 會把 `BatScript.SelectionStart = BatScript.Text.Length; BatScript.ScrollToCaret(); BatScript.Focus();`（`Main.cs:7098-7100`），所以「一選完檔案就點助手按鈕」時，插入點在檔案結尾。
- 所有生成器寫法都是：
  ```csharp
  BatScript.SelectedText = "<命令片段>\r\n...\r\n\r\n";
  if (Main.AutoDelay.Checked)
  {
      BatScript.SelectedText = "echo 延时1秒\r\nchoice /t 1 /d y /n >nul \r\n\r\n";
  }
  ```
  按上述語義，第二次 `SelectedText =` 會**接在第一次片段之後**（不是覆蓋；因為第一次寫入後選取已折疊），形成「命令片段 + 延時塊」。
- 若使用者先在編輯區選取一段文字（例如要替換某段），再按助手按鈕，該選取會**被整個片段取代**，且之後的延時塊接在片段後。這是原版「插入腳本」真正的行為：**插入點/選取替換語義**，不是固定附加到檔尾。
- 生成片段一律以 `\r\n\r\n` 結尾（兩個 CRLF），即片段後留一個空行；命令行與 `echo` 行之間是單一 `\r\n`。

> **Rust 對應**：目前 `ui_scripts` 的 `script_text` 只是 `TextEdit::multiline`，按鍵/觸控按鈕直接 `Job::Shell` 執行，**沒有**「插入到目前游標/選區」的路徑。要 1:1，必須先取得 egui `TextEditState` 的 `CCursorRange`，把片段取代選區（或插入於游標）並把游標移到片段結尾。

### 1.4 `AutoDelay` 與「1 秒延時塊」

- `Main.AutoDelay`：`MaterialSwitch`，`Main.cs:2306-2307`；文字 `自动延时`（`Main.resx:4133`）。初始 `Checked=false`（resx 未設定 Checked）；進入 TabPage6 後先 `AutoDelay.Enabled=false`（`Main.cs:5013`），選取腳本後才啟用（`Main.cs:7091`）。
- 開啟時，各生成器在片段後追加的固定字串（使用 `choice.exe`，Windows 內建；`/d y /n` 表示預設 y、不顯示提示）：
  ```bat
  echo 延时1秒
  choice /t 1 /d y /n >nul 
  ```
  字串精確為 `"echo 延时1秒\r\nchoice /t 1 /d y /n >nul \r\n\r\n"`，注意 `>nul` 後有一個空格、最後有空行。
- **有判斷 `AutoDelay` 的生成器**：`keySimu2Gen` 全部六個按鈕（391-449）、`runCtl2Gen.LoopOK`（352-355）、`runCtl2Gen.DelayOK` 不判斷（它本身就是自訂延時）、`softSimu2Gen` 全部四個分支（228-231、237-240、246-249、255-258）、`TouchSimuCtl.SaveOne`（668-671、676-679）。
- **不判斷 `AutoDelay` 的**：`sysCtl2Gen` 四個重啟按鈕（453-475）、`newScriptFile2Gen`。
- **原版 bug（誤用 `Main.CheckBox1`）**：
  - `sysCtl2Gen.SaveOne_Click`（`sysCtl2Gen.cs:480`）：`if (MyProject.Forms.Main.CheckBox1.Checked)` → 追加 1 秒延時塊。
  - `TouchSimuCtl.SaveSwipe_Click`（`TouchSimuCtl.cs:686`）：同樣判斷 `Main.CheckBox1.Checked`。
  - `Main.CheckBox1` 是 TabPage3 的 `MaterialCheckbox`，文字 `显秒`（`Main.resx:7805`），用途是「狀態列顯秒」：`Main.cs:5796-5803` 會依它寫 `settings put secure clock_seconds`。它**不是** `AutoDelay`。
  - 結果：原版在 `sysCtl2Gen` 的「发送字符」、`TouchSimuCtl.SaveSwipe` 這兩個路徑，只有當使用者在 TabPage3 勾了「显秒」時才會加延時；勾「自动延时」反而不影響它們。這是跨表單複製貼上的歷史遺留。

### 1.5 編碼、換行、檔案位置

- 新腳本模板第一行是 `chcp 65001`，作者意圖是讓 `cmd.exe` 以 UTF-8 顯示/執行後續中文 `echo`。
- 原版 `File.WriteAllText(String, String)`（.NET Framework）與模板都用 UTF-8 **無 BOM**；行尾 CRLF。
- 位置：`Application.StartupPath + "\\Script\\" + 名稱 + ".bat"`（`newScriptFile2Gen.cs:262`），即 **exe 所在目錄的 `Script` 子目錄**（不是 `%APPDATA%`，也不是文件對話框選的位置）。`FileBat.Path` 同樣是 `Application.StartupPath + "\\Script"`（`Main.cs:5009`），Pattern `*.bat`（`5010`）。
- 原版沒有建立 `Script` 目錄的程式碼；發佈包應自帶此目錄。若目錄不存在，`FileListBox` 不會顯示檔案、`File.WriteAllText` 會拋 `DirectoryNotFoundException`（`newScriptFile2Gen` 無 try/catch）。
- `newScriptFile2Gen` 的名稱未過濾路徑字元或 `..`，可形成子路徑/路徑穿越（原版行為）。
- `SAR_Click` 的 `Process.Start(obj)`（`Main.cs:6257`）是 Windows ShellExecute 開啟 `.bat`（等價於雙擊/`cmd /c` 執行那個檔案）；原版**不是**在程式內解析 `.bat`，也不是逐行 `adb shell`。

### 1.6 原版無防護與已知 bug 清單（复刻決策用）

| # | 位置 | 行為 |
|---|---|---|
| 1 | `newScriptFile2Gen.cs:263-268` | 先彈「完成／已在Script目录下保存了脚本！」再檢查檔案存在；同名時仍先顯示成功對話框，之後 SnackBar「文件已存在！」、不關窗、不寫入 |
| 2 | `newScriptFile2Gen.cs:262-269` | 名稱不做任何校驗；無 try/catch；`Script` 目錄需先存在 |
| 3 | `keySimu2Gen.cs:394,404,...` | 六個按鈕末字串的尾隨空格、echo 文案與 `3 ` 尾隨空格皆原樣 |
| 4 | `sysCtl2Gen.cs:480`、`TouchSimuCtl.cs:686` | 誤用 `Main.CheckBox1`（显秒）而非 `AutoDelay` |
| 5 | `sysCtl2Gen.cs:467,473` | Recovery/Fastboot 片段不帶 `-s`，與同表單其他命令不一致 |
| 6 | `runCtl2Gen.cs:350` | `checked(ToInteger(TextBox2.Text)+1)`；非數字會拋例外；空串按 VB 慣例為 0 → `num=1` → 0 次循環；負數會造成無限循環 |
| 7 | `runCtl2Gen.cs:351` | 變數名不校驗，可含空白/符號導致 `.bat` 語法錯誤 |
| 8 | `softSimu2Gen.cs:224`、`TouchSimuCtl.cs:665` | 直接 `SelectedItem.ToString()`；未選取時 NullReference（設計上 ComboBox 有預設索引可避開） |
| 9 | 多處 | 座標/延時/包名無校驗、無跳脫；`input text "<TextBox1.Text>"` 只包一層雙引號，內含 `"` 或換行會壞 |
| 10 | `MaterialButton1`（`keySimu2Gen`、`sysCtl2Gen`）、`MaterialButton14`（Main）、`Label8_Click`（TouchSimuCtl）、`TextChanged`/`CheckedChanged` 空方法 | 死控件/殘留事件，不參與功能 |
| 11 | `LongMsgBox.cs` | `WipeApk`（关闭）位於 `(352,504)`、`MaterialButton1`（清除数据）位於 `(584,496)`，都超出 `ClientSize 411x475`；主程式又把視窗改小，按鈕在設計座標上不可見（細節見 §2.7） |
| 12 | `Main.cs:5009-5020` | 切入 TabPage6 時假設 `Script` 目錄存在；未選腳本前禁用編輯/助手，`BatScript.Text="未选择脚本"` |

---

## 2. 逐表單／類別規格

> 每節固定含：用途、控件與文字（來源行號）、事件與生成內容、存檔與路徑、與 Main 的互動、邊界行為。

### 2.1 `newScriptFile2Gen`（新建腳本）

**用途**：在主程式 `Script` 目錄建立一個新的 `.bat` 空白模板，寫入後刷新 `FileBat` 清單；不直接執行。

**視窗**：`Text = "新建脚本"`（`newScriptFile2Gen.cs:249`）；`ClientSize = 381x254`（`:234`）；`FormBorderStyle = FixedSingle`（`:241`）；`MaximizeBox/MinimizeBox = false`（`:244-245`）；`StartPosition = CenterScreen`（`:248`）；`MaterialForm.FormStyle = ActionBar_None`（`:242`，不畫 Material 標題列）；`Load` 未改尺寸。

**控件**（全部 `InitializeComponent`）：

| 控件 | 型別 | 文字／Hint | 初始值 | 位置/備註 |
|---|---|---|---|---|
| `TextBox1` | `MaterialTextBox2` | Hint `名称`（`:137`） | 空 | `(24,40)`；腳本名稱 |
| `TextBox2` | `MaterialTextBox2` | Hint `作者`（`:165`） | 空 | `(24,96)`；作者 |
| `TextBox3` | `MaterialTextBox2` | Hint `时间`（`:193`） | `Load` 時 `Conversions.ToString(DateAndTime.Now)`（`:256`） | `(24,160)`；本地化日期時間字串 |
| `CreateNew` | `MaterialButton` | `创建`（`:227`）；Icon `check` | — | `(232,104)`；Click → `ChangeBatPer_Click` |
| `TextBox4` | `System.Windows.Forms.TextBox` | 無 | 空 | `(232,336)`、`Multiline=true`、`Size 80x63`（`:124-127`）；位於客戶區外，作模板緩衝區，非使用者可見欄位 |
| `ContextMenuStrip1` | `ContextMenuStrip` | — | 空 | `Size 61,4`（`:122`），未被任何控件引用，殘留 |

**事件**：

1. `NewScript_Load`（`:254-257`）：`TextBox3.Text = Conversions.ToString(DateAndTime.Now);`（例：`2026/12/31 4:15:00`，格式依 Windows 地區設定）。
2. `CreateNew.Click` → `ChangeBatPer_Click`（`:259-272`）：
   ```csharp
   TextBox4.Text = "chcp 65001\r\n@echo off \r\necho 脚本名称[" + TextBox1.Text + "]\r\necho 作者[" + TextBox2.Text + "]\r\necho 创建日期[" + TextBox3.Text + "]\r\n\r\nrem ======= 请从以下位置开始编辑脚本 =======\r\n\r\n";
   string path = Application.StartupPath + "\\Script\\" + TextBox1.Text + ".bat";
   runCmd.Msgbox2(this, "完成", "已在Script目录下保存了脚本！");   // 先彈，再檢查檔案存在
   if (File.Exists(path)) { runCmd.SnackBar(this, "文件已存在！"); return; }
   File.WriteAllText(path, TextBox4.Text);                       // UTF-8 無 BOM（.NET Framework 預設）
   MyProject.Forms.Main.FileBat.Refresh();
   Close();
   ```
   產生的檔案內容（`<name>`、`<author>`、`<time>` 為 TextBox 值；`@echo off ` 後有一個空格；結尾有兩個 CRLF）：
   ```bat
   chcp 65001
   @echo off 
   echo 脚本名称[<name>]
   echo 作者[<author>]
   echo 创建日期[<time>]

   rem ======= 请从以下位置开始编辑脚本 =======

   ```
   這是一個**可直接編輯的 cmd.exe 批處理檔**，不是 adb shell 腳本；第一行切換代碼頁 65001，之後 `echo` 顯示名稱/作者/日期，`rem` 是註解行，提示使用者從下面開始編輯。

**存檔**：`<Application.StartupPath>\Script\<TextBox1.Text>.bat`，UTF-8 無 BOM、CRLF；同名不覆寫、不關窗；`FileBat.Refresh()` 後關窗。無檔案對話框。

**與 Main 互動**：`MyProject.Forms.Main.FileBat.Refresh()`（`:270`）；`FileBat` 是 `Microsoft.VisualBasic.Compatibility.VB6.FileListBox`，Path/Pattern 由 Main 設定；新檔建立後不會自動選取。

---

### 2.2 `keySimu2Gen`（按鍵模擬）

**用途**：把「硬體按鍵/截屏」的 adb 命令片段插入主編輯區 `BatScript`，不是直接對裝置執行。

**視窗**：`Text = "按键模拟"`（`keySimu2Gen.cs:387`）；設計 `ClientSize = 450x236`（`:370`）；`Load` 改 `Width = 430; Height = 200`（`:453-454`）；`FormBorderStyle = FixedSingle`、`Sizable=false`、`StartPosition=CenterScreen`、`MaximizeBox/MinimizeBox=false`（`:378-386`）。

**控件**：

| 控件 | 型別 | 文字 | Icon（資源名） | 位置 | 事件／備註 |
|---|---|---|---|---|---|
| `HomeBtn` | MaterialButton | `主页`（`:345`） | `checkbox_blank_circle_outline` | `(40,64)` | `HomeBtn_Click` → keyevent 3 |
| `BackBtn` | MaterialButton | `返回`（`:327`） | `triangle_outline2` | `(160,64)` | `BackBtn_Click` → keyevent 4 |
| `MulBtn` | MaterialButton | `多任务`（`:291`） | `crop_square` | `(280,64)` | `MulBtn_Click` → keyevent 187 |
| `LSBtn` | MaterialButton | `锁屏`（`:309`） | `lock_outline` | `(40,112)` | `LSBtn_Click` → keyevent 26 |
| `SCBtn` | MaterialButton | `截屏`（`:273`） | `cellphone_screenshot` | `(160,112)` | `SCBtn_Click` → `screencap -p /sdcard/screen.png` |
| `MuteBtn` | MaterialButton | `静音`（`:255`） | `volume_off` | `(280,112)` | `MuteBtn_Click` → keyevent 164 |
| `MaterialButton1` | MaterialButton | `静音`（`:363`） | `volume_off` | `(428,238)` | **死控件**：屬性為自動屬性，無 Click 綁定；且在 `430x200` 視窗之外，不可見 |

**按鍵代碼與片段**（每段格式：`adb -s <dev> shell <cmd>\r\necho <文案>\r\n\r\n`；若 `Main.AutoDelay.Checked` 再追加延時塊）：

| 按鈕 | 事件行號 | 命令（含尾隨空格） | echo 文案 |
|---|---|---|---|
| 主页 | `391-399` | `adb -s <dev> shell input keyevent 3 ` | `模拟主页键` |
| 返回 | `401-409` | `adb -s <dev> shell input keyevent 4 ` | `返回键` |
| 多任务 | `411-419` | `adb -s <dev> shell input keyevent 187 ` | `多任务` |
| 锁屏 | `421-429` | `adb -s <dev> shell input keyevent 26 ` | `锁屏` |
| 截屏 | `431-439` | `adb -s <dev> shell /system/bin/screencap -p /sdcard/screen.png` | `截屏` |
| 静音 | `441-449` | `adb -s <dev> shell input keyevent 164 ` | `静音` |

- `HomeBtn_Click` 的原始字串（其餘同構）：
  ```csharp
  BatScript.SelectedText = "adb -s " + ConnDevice.Text + " shell input keyevent 3 \r\necho 模拟主页键\r\n\r\n";
  if (Main.AutoDelay.Checked) BatScript.SelectedText = "echo 延时1秒\r\nchoice /t 1 /d y /n >nul \r\n\r\n";
  Close();
  ```
- Keycode 語義：`3` = `KEYCODE_HOME`；`4` = `KEYCODE_BACK`；`187` = `KEYCODE_APP_SWITCH`；`26` = `KEYCODE_POWER`（原版文案叫「鎖屏」）；`164` = `KEYCODE_MICROPHONE_MUTE`（原版文案「靜音」；**不是** `91` = `KEYCODE_VOLUME_MUTE`）。截屏是按 Android 端 `screencap` 存到 `/sdcard/screen.png`，不是拉回 PC。
- **命令中 `keyevent 3 ` 的尾隨空格**是原版字串的一部分，複刻時若要逐字節一致需保留。

**存檔／路徑**：無；只寫入 `Main.BatScript.SelectedText`。之後由 `SAR` 保存並執行。

**與 Main 互動**：`MyProject.Forms.Main.BatScript.SelectedText`、`Main.ConnDevice.Text`、`Main.AutoDelay.Checked`、`Close()`（`keySimu2Gen.cs:391-449`）。

**邊界**：無座標/裝置校驗；若 `AutoDelay` 勾選，延時塊接在片段後；若使用者有選取範圍，先前的選取被片段取代、延時塊在片段後。

---

### 2.3 `runCtl2Gen`（運行控制）

**用途**：插入兩類「批處理運行控制」片段：`DelayOK` 的自訂秒數延時、`LoopOK` 的 `set /a` + `goto` 循環骨架。

**視窗**：`Text = "运行控制"`（`runCtl2Gen.cs:344`）；設計 `ClientSize = 478x370`（`:326`）；`Load` 改 `Width=450; Height=300`（`:367-368`）。

**控件**：

| 控件 | 型別 | 文字／Hint | 初始值 | 位置 | 事件 |
|---|---|---|---|---|---|
| `Label13` | Label | `延时`（`:182`） | — | `(32,40)` | — |
| `TextBox6` | MaterialTextBox2 | Hint `延时`（`:256`） | 空 | `(32,88)` | `DelayOK` 的秒數 |
| `DelayOK` | MaterialButton | `确定`（`:290`） | — | `(160,96)` | `DelayOK_Click`（`:359-363`） |
| `Label6` | Label | `循环`（`:247`） | — | `(32,168)` | — |
| `TextBox1` | MaterialTextBox2 | Hint `变量名`（`:219`） | `Text = "n"`（`:236`） | `(32,216)` | 迴圈變數名 |
| `TextBox2` | MaterialTextBox2 | Hint `循环次数`（`:191`） | 空 | `(168,216)` | 循環次數 |
| `LoopOK` | MaterialButton | `确定`（`:171`） | — | `(312,224)` | `LoopOK_Click`（`:348-357`） |
| `MaterialTextBox21` | MaterialTextBox2 | Hint `变量名`（`:302`） | `Text = "n"`（`:319`） | `(1352,848)` | **死控件**：Position 在客戶區外，未加入 `Controls`（僅建構），不參與任何事件 |

**事件與輸出**：

1. `DelayOK_Click`（`:361`）：
   ```csharp
   BatScript.SelectedText = "echo 延时" + TextBox6.Text + "秒\r\nchoice /t " + TextBox6.Text + " /d y /n >nul \r\n\r\n";
   Close();
   ```
   即：
   ```bat
   echo 延时<seconds>秒
   choice /t <seconds> /d y /n >nul 
   ```
   `<seconds>` 直接取 `TextBox6.Text`；`choice /t` 的合法範圍是 0–9999 秒（原版不檢查）。此按鈕**不**判斷 `AutoDelay`。

2. `LoopOK_Click`（`:350-351`）：
   ```csharp
   int num = checked(Conversions.ToInteger(TextBox2.Text) + 1);
   BatScript.SelectedText =
       "set " + v + "=0\r\n:" + v + "\r\nset /a " + v + "+=1\r\nIf %" + v + "%==" + num +
       " goto  " + v + v + "\r\necho 第 %" + v + "% 次循环\r\n\r\ngoto " + v + "\r\n:" + v + v + "\r\n";
   if (Main.AutoDelay.Checked) BatScript.SelectedText = "echo 延时1秒\r\nchoice /t 1 /d y /n >nul \r\n\r\n";
   ```
   其中 `v = TextBox1.Text`、`num = 循環次數 + 1`。若 `v="n"`、次數 `5`，片段為：
   ```bat
   set n=0
   :n
   set /a n+=1
   If %n%==6 goto  nn
   echo 第 %n% 次循环

   goto n
   :nn
   ```
   - 這是「先遞增再比較」的計數迴圈：`n` 從 0 起，每輪 `+1`，等於 `次數+1` 時跳到 `:nn`；`echo 第 %n% 次循环` 會印出 1..次數，共執行「次數」輪。生成時 `num` 已 `+1` 是為了讓最後一輪後退出。
   - **循環體要放在哪裡**：生成骨架把 `goto n` 接在 `echo 第 %n% 次循环` 後面；使用者要在兩者之間的空白行（`echo` 之後、`goto` 之前）插入要重複的 adb 命令。生成器本身只給骨架，不含 adb 命令。
   - 迴圈標籤是 `:<v>` 與 `:<v><v>`（`n` → `:n`、`:nn`）；`goto  ` 後有**兩個空格**，`goto n` 後只有一個空格。
   - 空 `TextBox2`（VB `Conversions.ToInteger("")` → 0）→ `num=1`，`n` 第一次 `set /a` 後為 1，立刻 `goto nn`，等於 0 輪。非數字會拋 `FormatException`/`OverflowException`（無 try/catch）。負數會使 `num<=0`，`n` 永遠追不上而無限迴圈（原版缺陷）。
   - 若 `AutoDelay` 勾選，1 秒延時塊會接在骨架之後（在 `:nn` 之後），所以**不在**循環體內。

**存檔／路徑**：無；只寫 `Main.BatScript.SelectedText`。

**與 Main 互動**：`Main.BatScript`、`Main.AutoDelay`。

---

### 2.4 `softSimu2Gen`（軟體控制）

**用途**：插入四種 Android 套件操作的 adb 命令片段。

**視窗**：`Text = "软件控制"`（`softSimu2Gen.cs:218`）；`ClientSize = 493x269`（`:206`）；`FormBorderStyle=FixedSingle`、`Sizable=false`、`StartPosition=CenterScreen`（`:210-217`）；`Load` 為空（`:275-277`）。

**控件**：

| 控件 | 型別 | 文字／Hint | 初始值 | 位置 | 事件 |
|---|---|---|---|---|---|
| `OperateType` | `MaterialComboBox` | Hint `操作`（`:146`）；選項：`启动软件`、`启动活动`、`强行停止`、`卸载软件`（`:149`） | `StartIndex=0`（`:155`） | `(16,40)` | `OperateType_SelectedIndexChanged`（`:263-273`）改 `pkg.Hint` |
| `pkg` | `MaterialTextBox2` | Hint `包名`（`:165`） | 空 | `(16,104)` | 選「启动活动」時 Hint 變 `包名/活动`，其餘 `包名` |
| `SaveOne` | `MaterialButton` | `确定`（`:199`） | — | `(312,112)` | `SaveOne_Click`（`:222-261`） |
| `Timerpkg` | `System.Windows.Forms.Timer` | — | `Interval=300`（`:134`） | 未加入 `Controls` | **未啟動、未綁 Tick**，死 Timer |
| `Timeract` | `System.Windows.Forms.Timer` | — | `Interval=300`（`:135`） | 未加入 `Controls` | 同上 |

**事件與輸出**（`SaveOne_Click`，以 `pkg.Text` 拼字串；若 `Main.AutoDelay.Checked` 追加延時塊，然後 `Close()`）：

| 選項（`OperateType.SelectedItem.ToString()`） | 行號 | 產生的命令 | echo 文案 |
|---|---|---|---|
| `启动软件` | `227` | `adb -s <dev> shell monkey -p <pkg> -c android.intent.category.LAUNCHER 1` | `启动活动：<pkg>`（原版確實是「活動」不是「軟體」） |
| `启动活动` | `236` | `adb -s <dev> shell am start -n <pkg>` | `启动活动：<pkg>` |
| `强行停止` | `245` | `adb -s <dev> shell am force-stop <pkg>` | `强制停止：<pkg>`（原版文案用「强制」） |
| `卸载软件` | `254` | `adb -s <dev> shell pm uninstall <pkg>` | `卸载软件：<pkg>` |

- `<pkg>` 直接取 `pkg.Text`，不驗證；「啟動活動」要輸入 `包名/Activity`（例如 `com.example/.MainActivity`），`am start -n` 才有效。
- 每段結尾 `\r\n\r\n`；`AutoDelay` 段為 `echo 延时1秒` + `choice /t 1 /d y /n >nul `（尾隨空格）。
- `OperateType.SelectedItem` 為 null 時 `ToString()` 會 NullReference；四個分支都不匹配時不寫入、不關窗。

**存檔／路徑**：無；只寫 `BatScript.SelectedText`。

**與 Main 互動**：`Main.BatScript`、`Main.ConnDevice`、`Main.AutoDelay`。

---

### 2.5 `sysCtl2Gen`（系統控制）

**用途**：插入「重啟類命令」與「發送字串 (`input text`)」片段。

**視窗**：`Text = "系统控制"`（`sysCtl2Gen.cs:446`）；`ClientSize = 624x374`（`:426`）；`Load` 改 `Width=620; Height=370`（`:489-490`）；`FormBorderStyle=FixedSingle`、`Sizable=false`、`StartPosition=CenterScreen`（`:437-445`）。

**控件**：

| 控件 | 型別 | 文字／Hint | 位置 | 事件 |
|---|---|---|---|---|
| `Label13` | Label | `重启`（`:360`） | `(32,48)` | — |
| `Button1` | MaterialButton | `关机(Poweroff)`（`:294`）；Icon `power` | `(32,96)` | `Button1_Click`（`:453-457`） |
| `Button4` | MaterialButton | `重启(Reboot)`（`:332`）；Icon `restore` | `(32,144)` | `Button4_Click`（`:459-463`） |
| `Button3` | MaterialButton | `恢复模式(Recovery)`（`:275`）；Icon `swap_vertical` | `(32,192)` | `Button3_Click`（`:465-469`） |
| `Button2` | MaterialButton | `线刷模式(Fastboot)`（`:313`）；Icon `flash` | `(32,240)` | `Button2_Click`（`:471-475`） |
| `Label2` | Label | `发送字符`（`:368`） | `(224,48)` | — |
| `MaterialCard1` | MaterialCard | — | `(232,96)`、`336x184` | 內含 `TextBox1` |
| `TextBox1` | `System.Windows.Forms.TextBox` | 無 Hint；`Multiline=true`、`ScrollBars` 預設 | 卡內 `(8,8)`、`320x168` | `SaveOne` 的字串來源 |
| `MaterialCard2` | MaterialCard | — | `(32,288)`、`384x56` | 內含 `Label1` |
| `Label1` | Label（紅字） | `因安卓与简体中文Windows采用编码不同，导致不支持发送中文字符。仅支持英文、数字和符号`（`:386`） | 卡內 `(8,8)`、`368x40` | — |
| `SaveOne` | MaterialButton | `确定`（`:401`） | `(424,296)` | `SaveOne_Click`（`:477-485`） |
| `MaterialButton1` | MaterialButton | `确定`（`:419`） | `(595,419)` | **死控件**：在客戶區外、未加入 `Controls`、無事件綁定 |

**事件與輸出**：

| 按鈕 | 行號 | 產生的命令（全部 `\r\n\r\n` 結尾） | echo 文案 | `AutoDelay` |
|---|---|---|---|---|
| 关机(Poweroff) | `453-457` | `adb -s <dev> shell reboot -p` | `执行关机命令` | 不判斷 |
| 重启(Reboot) | `459-463` | `adb -s <dev> shell reboot` | `执行重启命令` | 不判斷 |
| 恢复模式(Recovery) | `465-469` | `adb reboot recovery`（**無 `-s <dev>`**） | `进入Recovery` | 不判斷 |
| 线刷模式(Fastboot) | `471-475` | `adb reboot fastboot`（**無 `-s <dev>`**） | `进入Fastboot` | 不判斷 |
| 确定（發送字串） | `477-485` | `adb -s <dev> shell input text "<TextBox1.Text>"` | `发送字符：<TextBox1.Text>` | **判斷 `Main.CheckBox1.Checked`（显秒）**，不是 `AutoDelay` |

- 發送字串的精確字串：
  ```csharp
  BatScript.SelectedText = "adb -s " + ConnDevice.Text + " shell input text \"" + TextBox1.Text + "\"\r\necho 发送字符：" + TextBox1.Text + "\r\n\r\n";
  if (MyProject.Forms.Main.CheckBox1.Checked) BatScript.SelectedText = "echo 延时1秒\r\nchoice /t 1 /d y /n >nul \r\n\r\n";
  Close();
  ```
- `input text` 的內容直接放進雙引號，**不轉義**內部的 `"`；`TextBox1` 是多行，若含換行會原樣嵌進命令，破壞一行一命令。原版 Label1 明確說不支援中文（简体中文 Windows 與 Android 的編碼差異），只支援英文、數字與符號。Rust 若保留此功能，需決定是否原樣拼接，或加一層 Android `input text` 的 `%s`/跳脫處理（原版沒有）。
- Recovery/Fastboot **不帶 `-s`**，所以在多裝置時語義與同表單的關機/重啟不同；`adb reboot fastboot` 也不是 `adb reboot bootloader`，原版就是這個字串。

**存檔／路徑**：無；只寫 `BatScript.SelectedText`。

**與 Main 互動**：`Main.BatScript`、`Main.ConnDevice`、`Main.CheckBox1`（显秒）。

---

### 2.6 `TouchSimuCtl`（觸摸模擬）

**用途**：插入點擊/長按/滑動片段；另有兩個按鈕直接執行「顯示/關閉指針位置」，不插入腳本。

**視窗**：`Text = "触摸模拟"`（`TouchSimuCtl.cs:647`）；設計 `ClientSize = 578x451`（`:622`）；`Load` 改 `Width=560; Height=410`（`:657-658`）；`FormBorderStyle=FixedSingle`、`Sizable=false`、`StartPosition=CenterScreen`（`:638-646`）。

**控件**：

| 控件 | 型別 | 文字／Hint | 初始/可見 | 位置 | 事件 |
|---|---|---|---|---|---|
| `Label12` | Label | `单击`（`:513`） | 可見 | `(32,48)` | — |
| `Label13` | Label | `滑动`（`:521`） | 可見 | `(32,224)` | — |
| `OperateType` | `MaterialComboBox` | Hint `操作`（`:532`）；選項 `点击`、`长按`（`:535`） | `StartIndex=0`（`:541`）；`DropDownList` | `(32,88)` | `SelectedIndexChanged`（`:693-703`）：選「点击」→ `TextBox6.Visible=false`，否則 `true` |
| `TextBox10` | MaterialTextBox2 | Hint `横坐标`（`:290`） | 空 | `(32,144)` | 點擊/長按的 X |
| `TextBox7` | MaterialTextBox2 | Hint `纵坐标`（`:318`） | 空 | `(160,144)` | 點擊/長按的 Y |
| `TextBox6` | MaterialTextBox2 | Hint `延时`（`:458`） | `Load` 設 `Visible=false`（`:659`） | `(288,144)` | 長按持續毫秒 |
| `SaveOne` | MaterialButton | `确定`（`:615`） | — | `(416,152)` | `SaveOne_Click`（`:663-681`） |
| `ShowTouch` | MaterialButton | `显示指针位置`（`:577`）；Icon `ads_click_16dp_5F6368` | — | `(232,48)` | `ShowTouch_Click`（`:705-709`） |
| `HideTouch` | MaterialButton | `关闭指针位置`（`:558`）；同上 Icon | — | `(392,48)` | `HideTouch_Click`（`:711-715`） |
| `TextBox1` | MaterialTextBox2 | Hint `横坐标1`（`:346`） | 空 | `(32,264)` | 滑動起點 X |
| `TextBox4` | MaterialTextBox2 | Hint `纵坐标1`（`:374`） | 空 | `(160,264)` | 滑動起點 Y |
| `TextBox3` | MaterialTextBox2 | Hint `横坐标2`（`:402`） | 空 | `(32,328)` | 滑動終點 X |
| `TextBox2` | MaterialTextBox2 | Hint `纵坐标2`（`:430`） | 空 | `(160,328)` | 滑動終點 Y |
| `TextBox5` | MaterialTextBox2 | Hint `延时`（`:486`） | 空 | `(288,328)` | 滑動持續毫秒 |
| `SaveSwipe` | MaterialButton | `确定`（`:596`） | — | `(416,336)` | `SaveSwipe_Click`（`:683-691`） |
| （`Label8_Click`） | — | 空方法（`:651-653`） | — | — | 無對應 `Label8` 控件，殘留事件 |

**事件與輸出**：

1. `SaveOne_Click`（`:663-681`）：
   - 若 `OperateType.SelectedItem.ToString()` 等於 `"点击"`（`TextCompare: true`）：
     ```bat
     adb -s <dev> shell input tap <X> <Y>
     echo 点击：<X> <Y>
     ```
     其中 `<X> = TextBox10.Text`、`<Y> = TextBox7.Text`。
   - 否則（目前只可能是「长按」）：
     ```bat
     adb -s <dev> shell input swipe <X> <Y> <X> <Y> <ms>
     echo 点击：<X> <Y>，持续 <ms> 毫秒
     ```
     `<ms> = TextBox6.Text`（長按用 `input swipe` 同點起訖 + 持續時間模擬）。注意 echo 文案仍是 `点击`，不是「長按」。
   - 兩種路徑若 `Main.AutoDelay.Checked`，追加 1 秒延時塊；然後 `Close()`。
   - 原始字串（點擊分支，`:667`）：
     ```csharp
     "adb -s " + ConnDevice.Text + " shell input tap " + TextBox10.Text + " " + TextBox7.Text + "\r\necho 点击：" + TextBox10.Text + " " + TextBox7.Text + "\r\n\r\n"
     ```
2. `SaveSwipe_Click`（`:683-691`）：
   ```bat
   adb -s <dev> shell input swipe <x1> <y1> <x2> <y2> <ms>
   echo 从：<x1> <y1> 滑动到 <x2> <y2>，持续 <ms> 毫秒
   ```
   `<x1>=TextBox1.Text`、`<y1>=TextBox4.Text`、`<x2>=TextBox3.Text`、`<y2>=TextBox2.Text`、`<ms>=TextBox5.Text`。若 `Main.CheckBox1.Checked`（**显秒**）追加延時塊；不判斷 `AutoDelay`；`Close()`。
3. `ShowTouch_Click`（`:705-709`）：**直接執行**，不插入腳本：
   ```csharp
   runCmd.SC("adb -s " + Main.ConnDevice.Text + " shell settings put system pointer_location  1");
   runCmd.SnackBar(this, "已开启指针坐标");
   ```
   注意 `pointer_location` 與 `1` 之間有**兩個空格**；`SC` 走 `cmd.exe /c` 同步執行。
4. `HideTouch_Click`（`:711-715`）：同上，值為 ` 0`（兩個空格），SnackBar `已关闭指针坐标`。

**存檔／路徑**：無；只寫 `BatScript.SelectedText`。指針按鈕不改編輯區。

**與 Main 互動**：`Main.BatScript`、`Main.ConnDevice`、`Main.AutoDelay`、`Main.CheckBox1`（显秒，誤用）；`runCmd.SC`、`runCmd.SnackBar`。

**邊界**：無座標/延時校驗；空字串會生成 `input tap  ` 這類不完整命令。原版 `TextBox6` 在「点击」模式下隱藏但值仍保留，切回「长按」會沿用舊值。

---

### 2.7 `LongMsgBox`（提示）

**用途**：主程式的通用長訊息彈窗；`LoadData` 是一行 `MaterialLabel`，顯示 CPU 頻率表、APK 版本資訊等；**沒有輸入欄位**，正常出口是 `WipeApk`（关闭）。

**視窗**：`Text = "提示"`（`LongMsgBox.cs:174`）；`ClientSize = 411x475`（`:161`）；`FormBorderStyle=FixedSingle`、`Sizable=false`、`StartPosition=CenterScreen`、`MaximizeBox/MinimizeBox=false`（`:165-173`）；`Load` 為空（`:184-186`）。

**控件**：

| 控件 | 型別 | 文字 | 位置/大小 | 事件 |
|---|---|---|---|---|
| `MaterialCard2` | MaterialCard | — | `(0,24)`、`352x432`（`:138-147`） | — |
| `LoadData` | `MaterialLabel` | 由呼叫者設定 | 卡內 `(32,8)`、`248x384`（`:149-157`） | 無 |
| `WipeApk` | MaterialButton | `关闭`（`:134`）；Icon `window_close` | `(352,504)`、`120x32`（`:120-133`） | `WipeApk_Click`（`:179-182`）→ `Close()` |
| `MaterialButton1` | MaterialButton | `清除数据`（`:116`）；Icon `eraser` | `(584,496)`、`128x36`（`:102-115`） | **死控件**：無事件綁定、未加入 `Controls`（只在建構） |

> **座標疑點**：`WipeApk` 在 `(352,504)`、`MaterialButton1` 在 `(584,496)`，都超出 `ClientSize 411x475`。依設計器座標，這兩個按鈕在客戶區外，不可見；`MaterialCard2` 從 `(0,24)` 起，只覆蓋到 y=456。原版實際運行時可能由 `MaterialForm` 的 padding / AutoScale 重排，或此反編譯快照保留了不可靠的座標。無論如何，**語義上唯一出口是 `WipeApk.Close()`**；Rust 實作時應提供可見的關閉按鈕（不要照抄不可見座標）。

**呼叫者與實際內容**：

1. `Main.InfoApk_Click`（`Main.cs:5524-5540`）：先 `LongMsgBox.Show()`，設 `Width=270; Height=180`；執行 `adb -s <dev> shell dumpsys package <pkg> | findstr "version"` 與 `... | findstr "primaryCpuAbi"`，解析後把多行文字放 `LoadData.Text`。
2. `Main.ShowFreqTable(int cpu)`（`Main.cs:7119-7138`）：`LongMsgBox.Show()`；`Text = "CPU <cpu> 频率表"`；執行 `cat /sys/devices/system/cpu/cpu<cpu>/cpufreq/scaling_available_frequencies`，按空白拆成陣列，取 `0 .. UBound-1`（略過最後一個空項），每項 `/1000` 四捨五入 → MHz，組成 `"CPU <cpu> 频率表(MHz)\r\n\r\n"` + 每行一個 MHz；設 `Width = LoadData.Width - 240`（=8，原版算式）、`Height = LoadData.Height + 50`（=434）。

**存檔／路徑**：無。

**與 Main 互動**：`MyProject.Forms.LongMsgBox.Show()`、`LoadData.Text`、`Text`、`Width/Height`；無回傳值。

---

### 2.8 `config`（軟體設定；反編譯中未見開啟）

**用途**：一個 `System.Windows.Forms.Form`（非 MaterialForm）的舊式設定表單；讀寫 `My.Settings`。**在整份反編譯原始碼中沒有找到 `MyProject.Forms.config.Show()` 或 `new config()` 呼叫**；`MyProject.Forms` 有 `config` 單例（`MyProject.cs:30,56`）。主程式 `TabPage9` 已有等價控件（`AllowDg`、`RePathOnPhone`、`ClearInput`、`ClearOutput`），因此此表單極可能是舊版殘留/未接線。

**視窗**：`Text = "软件设置"`（`config.cs:335`）；`ClientSize = 335x187`（`:325`）；`FormBorderStyle=FixedSingle`、`StartPosition=CenterScreen`；`MaximizeBox` 未設 false（預設 true）；`MinimizeBox` 未設（預設 true）。

**控件與文字**（全部來自 `.cs`；`config.resx` 只有 `$this.Icon` 與 `Button1.Image`）：

| 控件 | 型別 | 文字／Hint | 初始/預設 | 事件 |
|---|---|---|---|---|
| `GroupBox3` | GroupBox | `ADB终端`（`:251`） | — | — |
| `CheckBox1` | CheckBox | `执行后清空输入`（`:264`） | Load 時 = `Settings.clearI`（`config.cs:348`） | `CheckedChanged`（`:355-366`）→ 寫 `clearI` 並 `Save()` |
| `CheckBox2` | CheckBox | `执行后清空之前的输出`（`:257`） | Load 時 = `Settings.clearO`（`:349`） | `CheckedChanged`（`:368-379`）→ 寫 `clearO` 並 `Save()` |
| `GroupBox1` | GroupBox | `软件管理`（`:274`） | — | — |
| `CheckBox4` | CheckBox | `允许降级安装`（`:280`） | Load 時 = `Settings.allowDowngrade`（`:351`） | `CheckedChanged`（`:381-383`）**空**（不寫回） |
| `GroupBox2` | GroupBox | `发送文件：手机端接收路径`（`:291`） | — | — |
| `TextBox1` | TextBox | 預設 `Text = "/sdcard/"`（`:313`） | Load 時 = `Settings.pushFilePath`（`:352`） | `TextChanged`（`:385-387`）**空**（不寫回） |
| `Button1` | Button（圖示） | 無文字（`TextAlign=MiddleRight`）；`Image` 來自 `config.resx` 的 `Button1.Image`（`:301`） | — | `Click`（`:389-391`）**空**（`FolderBrowserDialog1` 從未 Show） |
| `readInfo` | CheckBox | `主界面右侧显示手机信息`（`:320`） | Load 時 = `Settings.showInfo`（`:350`） | 無事件綁定（不寫回） |
| `FolderBrowserDialog1` | FolderBrowserDialog | — | — | 未使用 |

**與 Main 的互動**：無直接呼叫；欄位名稱與 `Main.cs` 的設定處理重複：
- `Main` 的 `AllowDg`（`Main.cs:6362-6373`）寫 `allowDowngrade`；`RePathOnPhone` + `MaterialButton6_Click`（`6375-6379`）寫 `pushFilePath`；`ClearInput`/`ClearOutput`（`6425-6449`）寫 `clearI/clearO`。
- `Main.TabControl1_SelectedIndexChanged` 的 `case 8`（`Main.cs:5022-5028`）把這些 Settings 載入主介面控件。
- `showInfo` 只在 `config.cs:350` 與 `MySettings.cs:146-154` 出現，`Main.cs` 沒有使用它。

**存檔／路徑**：`My.Settings`（.NET `ApplicationSettingsBase`；使用者範圍，通常存於 `%LOCALAPPDATA%` 下使用者的設定檔）。不是 `Script` 檔案。

**邊界**：Load 讀 5 個值，但只有 `clearI`/`clearO` 會被寫回；其餘三個欄位改了不會持久化（原版半成品狀態）。若 Rust 要「完整復刻設定頁」，應以 `Main` 的 TabPage9 行為（可用且會寫回）為準，而非此表單。

---

### 2.9 `runCmd`（靜態輔助類別）

不是表單，但所有表單與 Main 都依賴它，列出完整介面與行為：

| 成員 | 行號 | 行為 |
|---|---|---|
| `SC(string strCMD)` | `runCmd.cs:18-34` | `ProcessStartInfo.FileName="cmd.exe"; Arguments="/c " + strCMD; UseShellExecute=false; RedirectStandardInput/Output/Error=true; CreateNoWindow=true; Start(); StandardOutput.ReadToEnd(); Close();` 回傳 stdout。**同步阻塞、無逾時、只讀 stdout（stderr 大時理論上可能阻塞）**；不解析退出碼。 |
| `JumpWeb(string url)` | `36-43` | `ShellExecuteA(0, "open", url, "1", "1", SW_SHOWNORMAL=0)` 開啟網址。 |
| `InputKeyevent(string adbCommand, string device)` | `45-48` | `Interaction.Shell("cmd /c adb -s " + device + " shell input keyevent " + adbCommand, AppWinStyle.Hide)` → 直接執行，不寫腳本。Main 的硬體按鍵區（`Main.cs:6147-6196`）用它。 |
| `InputLongKeyevent(string adbCommand, string device)` | `50-53` | `cmd /c adb -s <device> shell input keyevent --longpress <code>`；Main 電源長按用 `KEYCODE_POWER`（`Main.cs:6172`）。 |
| `GetPkg(bool pkg, string device)` | `55-87` | `SC("adb -s <device> shell dumpsys window | findstr mCurrentFocus")`；按 `/` 分割，`pkg=true` 取包名片段，`false` 取 `/` 後片段並去掉 `}`；失敗回 `"获取中..."`。 |
| `CurrentMode()` | `89-97` | `SC("adb devices")`；最後 10 個字元以 `device` 開頭 → `"adb"`，否則 `"nodevices"`。 |
| `GetTime(string second)` | `99-102` | 秒數 → `X天Y时Z分`。 |
| `Msgbox2(Form, title, content, okBtn="确定", cancel=false, noBtn="取消")` | `104-107` | `new MaterialDialog(...).ShowDialog(form)`，回傳 `"OK"`/`"Cancel"` 等。 |
| `SnackBar(Form, content, duration=3000)` | `109-112` | `new MaterialSnackBar(content, duration).Show(form)`。 |
| `WriteLog(string op, string pkg)` | `114-117` | 回傳 `"\r\n" + yyyy-MM-dd_HH:mm:ss + "     " + op + "     " + pkg`。 |
| `CheckConnection(Form)` | `119-140` | 若 `CurrentMode()=="nodevices"`：`Msgbox2(form, "未检测到设备", "连接教程可查看目录下【连接教程.bat】。点击【重新连接】重试", "重新连接", cancel:true, "退出软件")`；選「重新连接」則 loop 直到有裝置；否則 `ProjectData.EndApp()` 結束程式。 |

**與 Main 的關係**：`Main_Load` 先 `runCmd.CheckConnection(this)`（`Main.cs:4722`）；切換到 TabPage6 時 `case 6` 也先 `runCmd.CheckConnection(this)`（`Main.cs:5000`）。所以原版在**沒有裝置時甚至無法進入腳本分頁**（會被引導重新連線或退出）。

---

## 3. 原版 `TabPage6`「控机脚本」分頁

> 這是整個工作流的中心，不是「執行一段 adb shell」；它是 **`.bat` 檔案管理器 + 文字編輯器 + 片段生成器面板 + 以 Windows Shell 執行**。

### 3.1 控件清單與文字（來自 `Main.resx`）

`TabPage6` 的子控件由 `Main.cs:9411-9418` 掛載：`MaterialLabel30`、`MaterialButton14`、`SAR`、`Card10`、`Card9`、`MaterialCard8`。文字由 `resources.ApplyResources(...)` 套用 `Main.resx`：

| 控件 | 型別（Main.cs） | 文字 | resx 行號 | 說明 |
|---|---|---|---|---|
| `TabPage6` | TabPage | `控机脚本` | `Main.resx:7808` | 分頁 |
| `MaterialLabel30` | MaterialLabel（UseAccent，H5） | `自动化控机脚本` | `3470` | 頁面標題 |
| `MaterialButton14` | MaterialButton | `保存并运行` | `3667` | Icon `check`（`Main.cs:9430`）；**死控件**：屬性為自動屬性、無 Click 綁定（`Main.cs:2313-2314`），掛在 TabPage6（`9413`）但點擊無效 |
| `SAR` | MaterialButton | `保存并运行` | `5740` | Icon `play`（`9441`）；真正的事件鈕，見 §3.2 |
| `Card10` | MaterialCard | — | — | 放「插入腳本」工具列（`Main.cs:9448-9459`） |
| `MaterialLabel32` | MaterialLabel（UseAccent，Subtitle1） | `插入脚本` | `531` | Card10 內 |
| `ScriptSimu` | MaterialButton | `脚本控制` | `4670` | Icon `script_text_outline`；→ `runCtl2Gen.Show()` |
| `SysSimu` | MaterialButton | `系统控制` | `290` | Icon `cog`；→ `sysCtl2Gen.Show()` |
| `SoftSimu` | MaterialButton | `软件控制` | `208` | Icon `package_variant`；→ `softSimu2Gen.Show()` |
| `BtnSimu` | MaterialButton | `按键模拟` | `6708` | Icon `keyboard_variant`；→ `keySimu2Gen.Show()` |
| `TouchSimu` | MaterialButton | `触摸模拟` | `6838` | Icon `gesture_tap_button`；→ `TouchSimuCtl.Show()` |
| `AutoDelay` | MaterialSwitch | `自动延时` | `4133` | 開啟時各生成器追加 1 秒延時塊（§1.4）；初始 disabled |
| `Card9` | MaterialCard | — | — | 放「腳本選擇」區（`Main.cs:9529-9536`） |
| `MaterialLabel33` | MaterialLabel（UseAccent，Subtitle1） | `脚本选择` | `577` | Card9 內 |
| `FileBat` | `Microsoft.VisualBasic.Compatibility.VB6.FileListBox` | — | — | `Path`=`<exe>\Script`、`Pattern=*.bat`（由 Main 設定，`5009-5011`） |
| `ReFS` | MaterialButton | `刷新` | `5368` | Icon `restore`；→ `FileBat.Refresh()` |
| `NewScript` | MaterialButton | `新建` | `83` | Icon `check`；→ `newScriptFile2Gen.Show()` |
| `MaterialCard8` | MaterialCard | — | — | 放「腳本編輯區」（`Main.cs:9571-9578`） |
| `MaterialLabel31` | MaterialLabel（UseAccent，Subtitle1） | `脚本编辑区` | `3525` | Card8 內 |
| `BatScript` | `MaterialMultiLineTextBox` | 初始空（resx `6623`），Main 進頁面後設 `未选择脚本`（`Main.cs:5020`） | — | `BackColor=White`、`BorderStyle=None`（`9579-9585`）；`resx:3591` 有 `ZoomFactor=0.9`；初始 `Enabled=false` |

> `MaterialButton14` 與 `SAR` 同名 `保存并运行`，前者是設計器複製殘留；`NewScript` 的 Icon 是 `check` 而不是「+」，原版如此。

### 3.2 生命週期、事件與行號

| 時機／處理函式 | 行號 | 行為 |
|---|---|---|
| `Main_Load` | `Main.cs:4699` 起；裝置清單 `4731-4734`；預設頁 `4735-4737` | 啟動時檢查四個執行組件（`AdbWinApi.dll`、`adb.exe`、`AdbWinUsbApi.dll`、`Connector.cmd`），缺失即退出（`4704-4708`）；`runCmd.CheckConnection(this)`（`4722`）；用 `adb devices` 拆出序號填充 `ConnDevice`（`4731-4734`）；依 `Settings.StartPageIndex` 設 `MaterialTabControl1.SelectedIndex`（`4735-4737`） |
| `MaterialTabControl1.SelectedIndexChanged` → `case 6` | `4936-5036`；case 6 在 `4999-5021` | 進入 TabPage6 的完整初始化，見下方 |
| `FileBat_SelectedIndexChanged` | `7084-7107` | 選取 `.bat` → 讀檔載入 `BatScript`、啟用控件、游標移到文末 |
| `NewScript_Click` | `7109-7112` | `MyProject.Forms.newScriptFile2Gen.Show()` |
| `ReFS_Click` | `7114-7117` | `FileBat.Refresh()` |
| `SAR_Click` | `6253-6259` | 寫回目前選取檔案、`Process.Start` 執行、SnackBar `已启动` |
| `TouchSimu_Click` | `6270-6273` | `TouchSimuCtl.Show()` |
| `ScriptSimu_Click` | `6275-6278` | `runCtl2Gen.Show()` |
| `BtnSimu_Click` | `6280-6283` | `keySimu2Gen.Show()` |
| `SysSimu_Click` | `6285-6288` | `sysCtl2Gen.Show()` |
| `SoftSimu_Click` | `6290-6293` | `softSimu2Gen.Show()` |
| `TabPage6_Click` | `7080-7082` | 空方法 |
| `Main_Load2` | `4930-4934` | 設 `Height=580; Width=xpkjWidth`（與 TabPage6 無直接關聯） |
| `DSPI_SelectedIndexChanged` 比對頁籤名稱「控机脚本」 | `Main.cs:7043-7078`；`7070-7072` | `defPage = 6`（即 `MaterialTabControl1.SelectedIndex = 6`，不是 5；`TabPage6` 在 `MaterialTabControl1.Controls` 中的順序見 `7470`；這裡明確是 `case 6`） |

**進入 TabPage6（`Main.cs:4999-5021`）逐步**：

1. `runCmd.CheckConnection(this);`（`5000`）——沒裝置就彈連線對話框；這意味著**原版必須先連上裝置才能使用腳本分頁**（即使只是編輯 `.bat`）。
2. `n = 0;`（`5001`）——某種未在此分支使用的計數器重置。
3. 首次提示（`5002-5008`）：
   ```csharp
   if (!MySettingsProperty.Settings.assHelp)
   {
       runCmd.Msgbox2(this, "提示", "初次使用请观看视频教程", "去观看且不再提示");
       runCmd.JumpWeb("https://www.bilibili.com/video/BV1RS4y1D7zg/");
       MySettingsProperty.Settings.assHelp = true;
       MySettingsProperty.Settings.Save();
   }
   ```
   注意：不論使用者是否關閉對話框，都會開啟瀏覽器並把 `assHelp` 設為已看過。
4. `FileBat.Path = Application.StartupPath + "\\Script";`（`5009`）；`FileBat.Pattern = "*.bat";`（`5010`）；`FileBat.Refresh();`（`5011`）。
5. 停用：`BatScript`、`AutoDelay`、`ScriptSimu`、`SysSimu`、`SoftSimu`、`BtnSimu`、`TouchSimu`、`SAR`（`5012-5019`）。
6. `BatScript.Text = "未选择脚本";`（`5020`）。

**`FileBat_SelectedIndexChanged`（`7084-7107`）**：

```csharp
string path = string.Concat(Application.StartupPath + "\\Script", "\\", FileBat.FileName);
try {
    BatScript.Text = File.ReadAllText(path);
    BatScript.Enabled = true; AutoDelay.Enabled = true;
    ScriptSimu.Enabled = true; SysSimu.Enabled = true; SoftSimu.Enabled = true;
    BtnSimu.Enabled = true; TouchSimu.Enabled = true; SAR.Enabled = true;
    BatScript.SelectionStart = BatScript.Text.Length;
    BatScript.ScrollToCaret();
    BatScript.Focus();
} catch (Exception) { /* 吞掉 */ }
```
- 檔案以 `File.ReadAllText(path)` 讀入（.NET Framework 預設偵測 BOM/UTF-8 無 BOM 由 StreamReader 預設 UTF-8）。若讀取失敗（檔案被刪/權限/編碼），例外被吞掉：控制項保持先前狀態（可能是上一個檔案或 `未选择脚本`、disabled）。
- 成功才把 8 個控件設為 enabled，並把插入點移到文末。

**`SAR_Click`（`6253-6259`）**：

```csharp
string obj = Application.StartupPath + "\\Script\\" + FileBat.FileName;
File.WriteAllText(obj, BatScript.Text);
Process.Start(obj);
runCmd.SnackBar(this, "已启动");
```
- 不做二次確認、不檢查 `FileBat.FileName` 是否為空（按鈕在未選檔時 disabled，但若檔案清單在選取後被清空或已刪除，仍可能寫到 `Script\` 目錄路徑）、不捕捉例外、不等程序結束。
- 寫入為 UTF-8 無 BOM；`Process.Start` 交給 Windows Shell（等同雙擊 `.bat`）。
- `SnackBar` 立即顯示 `已启动`，不保證 `.bat` 本身執行成功。

### 3.3 `.bat` 的執行路徑與命令格式

- **執行路徑**：`SAR` → `File.WriteAllText(<exe>\Script\<FileBat.FileName>, BatScript.Text)` → `Process.Start(.bat 完整路徑)` → Windows ShellExecute → `cmd.exe` 解析該 `.bat`。
- **不是** `runCmd.SC`，**不是** Rust 目前的 `Job::Script` 逐行 `adb shell`；`.bat` 內的每一行是由 `cmd.exe` 處理的批處理語法。
- 原版生成器只會產生下列語法元素：
  - `chcp 65001`（切換主控台代碼頁為 UTF-8；模板第一行）
  - `@echo off `（關閉回顯；尾部有一個空格）
  - `echo ...`（顯示文字；**不是註解**）
  - `rem ...`（真正的註解；模板中的分隔行）
  - `choice /t N /d y /n >nul`（等待 N 秒；`choice.exe`；`/d y` 預設答 y；`/n` 不顯示選項；`>nul` 丟棄輸出）
  - `set <var>=0`、`set /a <var>+=1`（變數/算術）
  - `:<label>`（標籤）、`goto <label>`、`If %<var>%==<num> goto  <label>`（條件跳轉）
- 生成器片段開頭的 `adb -s <dev> shell ...` 與 `echo ...` 都是 `.bat` 的一行；因為第一行 `chcp 65001`，UTF-8 的中文 `echo` 才能在簡體中文 Windows 的 cmd 中正常顯示（但仍受限於 cmd 字型/代碼頁）。
- `BatScript` 是純文字編輯區，**理論上可手寫任意 cmd 語法**（`for`、`if`、`call`、`start` 等）；原版不限制也不解析。Rust 若只做「逐行 adb shell」，就無法承載原版手寫 `.bat` 的任意性。
- `runCmd.SC`（`runCmd.cs:18-34`）是另一條路：`cmd.exe /c <cmd>` 同步執行並回傳 stdout，供原版其他功能（讀裝置資訊、設定、重啟等）使用；TabPage6 的 `SAR` 不用它，所以沒有輸出回顯、沒有退出碼、沒有逾時。

### 3.4 原版 `TabPage6` 的狀態語義（复刻必須注意）

1. 初始：`BatScript` disabled、文字 `未选择脚本`；`AutoDelay` 與五個助手鈕、`SAR` disabled；`NewScript`/`ReFS`/`FileBat` 可用。（`FileBat` 未 disabled。）
2. 選檔成功：`BatScript` enabled 並載入內容；其餘 8 個控件 enabled；游標在檔尾。
3. 助手鈕：開表單（`Show()` 非 `ShowDialog()`，非模態）；表單關閉後回到主編輯區。生成內容插入 `BatScript.SelectedText`。
4. `NewScript`：開 `newScriptFile2Gen`；成功建立後刷新 `FileBat`；不自動選取新檔、不改 `BatScript`。
5. `ReFS`：只 `FileBat.Refresh()`，不清空 `BatScript`、不重置狀態。
6. `SAR`：寫回並執行；不改變 `FileBat`/`BatScript` 狀態。
7. 切離再切回 TabPage6：重跑 case 6，再次停用全部控件並把 `BatScript.Text` 設回 `未选择脚本`（即使之前已選檔）。這是原版的行為。

---

## 4. 所有生成片段的命令格式總表

> 每段皆以 `\r\n\r\n` 結尾；`AutoDelay` 追加固定延時塊 `echo 延时1秒\r\nchoice /t 1 /d y /n >nul \r\n\r\n`（`>nul` 後有一個空格）。`<dev>` = `Main.ConnDevice.Text`。

| # | 表單／按鈕 | 片段（不含末尾空行） | 判斷 AutoDelay | 備註 |
|---|---|---|---|---|
| 1 | `newScriptFile2Gen` 创建 | 見 §2.1 模板（`chcp 65001` / `@echo off ` / 名稱/作者/日期 / `rem`） | 否 | 直接寫檔 `Script\<name>.bat` |
| 2 | keySimu 主页 | `adb -s <dev> shell input keyevent 3 ` / `echo 模拟主页键` | 是 | `3` 後尾隨空格 |
| 3 | keySimu 返回 | `adb -s <dev> shell input keyevent 4 ` / `echo 返回键` | 是 | |
| 4 | keySimu 多任务 | `adb -s <dev> shell input keyevent 187 ` / `echo 多任务` | 是 | |
| 5 | keySimu 锁屏 | `adb -s <dev> shell input keyevent 26 ` / `echo 锁屏` | 是 | |
| 6 | keySimu 截屏 | `adb -s <dev> shell /system/bin/screencap -p /sdcard/screen.png` / `echo 截屏` | 是 | 存手機端 `/sdcard/screen.png` |
| 7 | keySimu 静音 | `adb -s <dev> shell input keyevent 164 ` / `echo 静音` | 是 | `164` = MICROPHONE_MUTE |
| 8 | runCtl DelayOK | `echo 延时<sec>秒` / `choice /t <sec> /d y /n >nul ` | 否 | 自訂秒數 |
| 9 | runCtl LoopOK | `set <v>=0` / `:<v>` / `set /a <v>+=1` / `If %<v>%==<count+1> goto  <v><v>` / `echo 第 %<v>% 次循环` / 空行 / `goto <v>` / `:<v><v>` | 是（接在骨架後，不在循環內） | `<v>` 預設 `n`；`goto  ` 兩個空格 |
| 10 | softSimu 启动软件 | `adb -s <dev> shell monkey -p <pkg> -c android.intent.category.LAUNCHER 1` / `echo 启动活动：<pkg>` | 是 | echo 文案是「活动」 |
| 11 | softSimu 启动活动 | `adb -s <dev> shell am start -n <pkg>` / `echo 启动活动：<pkg>` | 是 | `<pkg>` 需 `包名/Activity` |
| 12 | softSimu 强行停止 | `adb -s <dev> shell am force-stop <pkg>` / `echo 强制停止：<pkg>` | 是 | echo 文案是「强制」 |
| 13 | softSimu 卸载软件 | `adb -s <dev> shell pm uninstall <pkg>` / `echo 卸载软件：<pkg>` | 是 | |
| 14 | sysCtl 关机(Poweroff) | `adb -s <dev> shell reboot -p` / `echo 执行关机命令` | 否 | 不判斷 AutoDelay |
| 15 | sysCtl 重启(Reboot) | `adb -s <dev> shell reboot` / `echo 执行重启命令` | 否 | |
| 16 | sysCtl 恢复模式(Recovery) | `adb reboot recovery` / `echo 进入Recovery` | 否 | **無 `-s`** |
| 17 | sysCtl 线刷模式(Fastboot) | `adb reboot fastboot` / `echo 进入Fastboot` | 否 | **無 `-s`**；不是 `bootloader` |
| 18 | sysCtl 发送字符 | `adb -s <dev> shell input text "<text>"` / `echo 发送字符：<text>` | 否（誤判 `Main.CheckBox1` 显秒） | 只包一層雙引號、無跳脫；原版不支援中文 |
| 19 | TouchSimu 点击 | `adb -s <dev> shell input tap <x> <y>` / `echo 点击：<x> <y>` | 是 | |
| 20 | TouchSimu 长按 | `adb -s <dev> shell input swipe <x> <y> <x> <y> <ms>` / `echo 点击：<x> <y>，持续 <ms> 毫秒` | 是 | 同點起訖 swipe 模擬長按 |
| 21 | TouchSimu 滑动 | `adb -s <dev> shell input swipe <x1> <y1> <x2> <y2> <ms>` / `echo 从：<x1> <y1> 滑动到 <x2> <y2>，持续 <ms> 毫秒` | 否（誤判 `Main.CheckBox1` 显秒） | |
| 22 | TouchSimu 显示指针位置 | **直接執行** `adb -s <dev> shell settings put system pointer_location  1`（兩個空格） | — | 不插入腳本、不關窗；SnackBar `已开启指针坐标` |
| 23 | TouchSimu 关闭指针位置 | **直接執行** `adb -s <dev> shell settings put system pointer_location  0`（兩個空格） | — | 不插入腳本、不關窗；SnackBar `已关闭指针坐标` |
| 24 | LongMsgBox 关闭 | 無命令 | — | `Close()` |
| 25 | SAR 保存并运行 | 非生成器：`File.WriteAllText(<exe>\Script\<FileBat.FileName>, BatScript.Text)` + `Process.Start(...)` | — | 由 Windows `cmd.exe` 執行 `.bat` |

---

## 5. 原版參數、按鍵與行為對照

### 5.1 按鍵代碼

| 原版生成器標籤 | 命令 | Android KeyEvent | 備註 |
|---|---|---|---|
| 主页 | `input keyevent 3` | `KEYCODE_HOME` | 片段中 `3 ` 有尾隨空格 |
| 返回 | `input keyevent 4` | `KEYCODE_BACK` | |
| 多任务 | `input keyevent 187` | `KEYCODE_APP_SWITCH` | |
| 锁屏 | `input keyevent 26` | `KEYCODE_POWER` | 生成的是電源鍵（無長按） |
| 静音 | `input keyevent 164` | `KEYCODE_MICROPHONE_MUTE` | 不是音量靜音 91 |
| 截屏 | `shell /system/bin/screencap -p /sdcard/screen.png` | — | 不是按鍵 |
| （Main 硬體按鍵區） | `input keyevent 24/25`、`--longpress KEYCODE_POWER` 等 | `Main.cs:6147-6196` | 直接執行、不插入腳本（`runCmd.InputKeyevent`） |

### 5.2 可設定參數

| 位置 | 參數 | 型別/範圍 | 預設 | 說明 |
|---|---|---|---|---|
| `newScriptFile2Gen` | 名称 | 任意字串（無限制） | 空 | 檔名 `<name>.bat` |
| | 作者 | 任意字串 | 空 | 僅寫入模板 |
| | 时间 | 本地化日期時間字串 | `DateAndTime.Now` | 可手動改 |
| `keySimu2Gen` | 按鍵 | 固定六種 | — | 無循環/速率設定 |
| `runCtl2Gen` | 变量名 | 字串 | `n` | 批處理變數/標籤名，無校驗 |
| | 循环次数 | 文字→VB Integer | 空（→0，0 次） | 生成 `num = 次數+1` |
| | 延时秒 | 字串 | 空 | `choice /t <sec>`，0–9999 合法 |
| `softSimu2Gen` | 操作 | 四選一（DropDownList） | `启动软件` | |
| | 包名 | 字串 | 空 | 啟動活動需 `包名/活動` |
| `sysCtl2Gen` | 發送字串 | 多行字串 | 空 | 原文放進 `input text "<text>"` |
| `TouchSimuCtl` | 操作 | `点击` / `长按` | `点击` | 長按才顯示「延时」欄 |
| | X/Y | 字串 | 空 | 點擊/長按座標 |
| | 長按延时 | 字串（毫秒） | 空 | 只在「长按」顯示；生成為 swipe 的 duration |
| | x1/y1/x2/y2 | 字串 | 空 | 滑動座標 |
| | 滑動延时 | 字串（毫秒） | 空 | `swipe` duration |
| Main | `AutoDelay` | bool | false | 初始 disabled，選檔後啟用 |
| | `CheckBox1`「显秒」 | bool | false | 被 `sysCtl2Gen.SaveOne`、`TouchSimuCtl.SaveSwipe` 誤用 |
| | `FileBat` | `*.bat` 檔案 | — | `<exe>\Script` |
| | `assHelp` | bool | false | 首次進 TabPage6 提示看 B 站影片 |

### 5.3 原版與 Main 的耦合點（复刻時不要漏）

- **`ConnDevice.Text`**：所有 `adb -s` 都來自這裡；Rust 用 `selected_serial`（`ui.rs` 的 `serial_opt`）。
- **`AutoDelay`**：跨表單的全域開關。
- **`CheckBox1`「显秒」**：原版 `sysCtl2Gen`/`TouchSimuCtl` 的兩個生成器誤用它。
- **`BatScript.SelectedText`**：所有片段都插入這個控制項；位置/選取語義見 §1.3。
- **`FileBat`**：`newScriptFile2Gen` 成功後 `FileBat.Refresh()`；`FileBat_SelectedIndexChanged` 讀檔。
- **`assHelp`**：首次進入 TabPage6 的提示，屬 `My.Settings`。

---

## 6. Rust 專案現況（實際讀碼，快照時間見下）

> **注意**：盤點期間 `src/adb.rs`、`src/jobs.rs`、`src/model.rs`、`src/ui.rs` 正被其他工作流修改（`git status` 顯示 M）。下列行號與功能以 **2026-12-31 04:16 左右的快照**為準；`ui.rs` 已從約 2072 行增長到 2496 行。本文件只做規格，未改動任何 Rust 原始碼。若之後同儕再擴充，請以最新 `ui_scripts` 為準。

### 6.1 檔案與分頁

- `src/ui.rs`（2496 行）：`TABS`（`10-21`）共 10 個分頁：`設備概覽`、`應用管理`、`顯示與系統`、`系統介面`、`電池`、`腳本與模擬`（`Tab::Scripts`，索引 5）、`截圖`、`ADB 終端`、`設定`、`關於`。
- `src/jobs.rs`（422 行）：背景工作佇列；`Job::Script` 與 `Event::Script`。
- `src/adb.rs`（517 行）：直接啟動 `adb.exe`（不經 `cmd.exe`），`shell_action` 固定 `adb -s <serial> shell <cmd>`，逾時 40 秒。
- `src/model.rs`（396 行）、`src/main.rs`（363 行）、`src/lib.rs`。
- 設定檔：`config_path()`（`ui.rs:53-61`）優先 `%APPDATA%\GaojiToolkitRust\config.json`，否則工作目錄 `gaoji-toolkit-config.json`。

### 6.2 `Settings` 現況（`ui.rs:37-57`）

```rust
struct Settings {
    adb_path: String,
    dark_mode: bool,
    allow_downgrade: bool,
    clear_input: bool,
    clear_output: bool,
    start_page: usize,
}
```
- 已有：`allow_downgrade`（用於 `adb install -r -d`，`ui.rs:1495`）、`clear_input`/`clear_output`（ADB 終端，見 §6.3）、`start_page`。
- **仍缺**：`pushFilePath`（手機接收路径）、`showInfo`、`assHelp`、`script` 相關設定（例如上次選取的腳本）。
- 設定 UI（`ui_settings`，`2243-2374`）已有「允許降級安裝」「ADB 終端執行後清空輸入」「ADB 終端執行前清空輸出」「預設啟動頁」等控制項。

### 6.3 `ui_scripts` 現況（`ui.rs:1986-2129`）

1. **標題/文案**：`腳本與模擬`；腳本區標題 `控機腳本（每行一條 adb shell 指令；# 開頭為註解，逐條執行）`（`2009`）。
2. **編輯區**：`egui::TextEdit::multiline(&mut self.script_text)`（`2011-2015`）；初始內容（`ui.rs:390`）：
   ```text
   # 每行一條 adb shell 指令；# 開頭為註解。
   getprop ro.product.model
   wm size
   ```
   **無檔案、無儲存、無載入、無檔名**；`script_text` 只在記憶體。
3. **執行**：`指令間隔（毫秒）` DragValue，範圍 `0..=5000`（`2017-2018`）；按「執行腳本」→ `Job::Script { adb, serial, script, delay_ms }`（`2034-2039`）。
4. **`Job::Script` 實際語義**（`jobs.rs:352-392`）：
   ```rust
   for raw in script.lines() {
       let cmd = raw.trim();
       if cmd.is_empty() || cmd.starts_with('#') { continue; }
       log.push_str(&format!("$ {cmd}\n"));
       match client.shell_action(&serial, cmd).await {
           Ok(out) => { log.push_str(out.trim_end()); ... }
           Err(e) => { log.push_str(&format!("[錯誤] {e}\n")); return Err(log); }
       }
       if delay_ms > 0 { tokio::time::sleep(Duration::from_millis(delay_ms)).await; }
   }
   ```
   - 每行 trim；空行、`#` 開頭略過；**不支援 `//`、`rem`、`::` 等註解**。
   - 每行以 `adb -s <serial> shell <cmd>` 執行（`adb.rs` 的 `shell_action`），而不是 `.bat`。
   - 每條成功後睡 `delay_ms`；遇第一條失敗即中止並回傳目前 log（`Event::Script` 的 Err）；0 條可執行指令 → 錯誤「腳本沒有任何可執行指令」。
   - 無 `echo`/`chcp`/`set`/`set /a`/`goto`/`if`/`choice` 的批次語義；若把原版生成的內容貼進來，`echo 模拟主页键` 會變成交給 Android `sh` 的 `echo`，`set n=0` 也變成 Android shell 命令，`goto`/`choice` 不存在，會失敗。
5. **輸出**：`輸出` 多行唯讀 TextEdit（`2044-2050`）；`清空輸出` 只在非空時可用（`2022-2027`）。
6. **按鍵模擬**（`2054-2079`）：8 個 Button：`首頁`(3)、`返回`(4)、`最近任務`(187)、`電源`(26)、`音量 +`(24)、`音量 -`(25)、`靜音`(91)、`Enter`(66)。點擊直接 `Job::Shell { cmd: format!("input keyevent {code}") }`（`2069-2075`），**不插入 `script_text`**。
   - 與原版差異：原版 `keySimu2Gen` 只有 6 個（主頁 3、返回 4、多任務 187、鎖屏 26、截屏、靜音 164），全部**插入腳本**；Rust 多了音量/Enter、少了 164 與 `screencap -p /sdcard/screen.png`，且「靜音」是 91（VOLUME_MUTE）而非 164（MICROPHONE_MUTE）。
7. **觸控模擬**（`2082-2125`）：
   - `點擊`：X、Y 為 `DragValue 0..=4000`，直接 `input tap X Y`。
   - `滑動`：X1、Y1、X2、Y2（0..=4000），時間 `50..=3000` ms，直接 `input swipe X1 Y1 X2 Y2 ms`。
   - **無「長按」**、**無延時欄**（tap 無 duration；swipe 固定 50..3000）、**無指針位置開關**、**不插入腳本**。
8. **狀態**：腳本 busy 時鎖執行/清空；沒有「未選腳本」概念、沒有 `AutoDelay` 開關、沒有 `assHelp` 首次提示、沒有 `NewScript`/`ReFS`/`SAR`。

### 6.4 其他分頁的相關現況

- **ADB 終端**（`ui_terminal`，`2176-2241`）：輸入完整 adb 命令（`adb devices`、`adb -s <serial> shell getprop ...`）時用 `split_command_line` 後走 `Job::AdbCommand`；不是 `adb` 開頭時自動當 `adb shell` 子命令（`Job::Shell`）。`settings.clear_output` → 執行前清空輸出（`2204-2206`）；`settings.clear_input` → 成功/失敗後清空輸入（`827-829`、`863-865`）。**已對齊原版 `clearO`/`clearI` 的語義**（命名不同：Rust `clear_output` = 執行前清空輸出，對應原版 `clearO`；Rust `clear_input` = 完成後清空輸入，對應原版 `clearI`）。
- **應用管理**（`ui_apps`，`1280` 起）：啟動（`monkey -p <pkg> -c android.intent.category.LAUNCHER 1`，`1380`）、強制停止（`am force-stop <pkg>`，`1391`）、啟用/停用（`pm disable-user --user 0`，`1415`）、卸載（`pm uninstall --user 0` / `pm uninstall`，`1439/1451`）、清除資料、提取 APK、安裝 APK（可 `-d`，`1495`）。**但都是立即執行，不是插入腳本**；無 `am start -n` 任意 activity。
- **設備概覽的快速操作**（`1245-1263`；`ask_reboot` 在 `1266-1278`）：重啟系統（`""`）、Bootloader（`"bootloader"`）、Recovery（`"recovery"`）、EDL（`"edl"`）、關機（`"-p"`），`adb -s <serial> reboot [mode]`；**沒有 `adb reboot fastboot`（線刷/Fastboot）按鈕**；Recovery 是帶 `-s` 的（原版 `sysCtl2Gen` 的 Recovery 不帶 `-s`）。
- **截圖**（`ui_screenshot`，`2131-2174`）：`adb exec-out screencap -p` 拉 PNG 到 PC，並顯示預覽；原版 `keySimu2Gen` 的「截屏」只是 `shell /system/bin/screencap -p /sdcard/screen.png`（存手機端，不拉回）。
- **設定**：見 §6.2。
- **尚無**：`LongMsgBox` 這種獨立長訊息表單（Rust 有 `confirm` modal 與錯誤列，但沒有 CPU 頻率/APK 資訊的通用彈窗）、`pushFilePath`（ADB push 接收路径）設定、`showInfo`、`assHelp`。

---

## 7. 原版 vs Rust 差距矩陣

| # | 原版項目 | 原版行為 | Rust 現況（04:16 快照） | 狀態 |
|---|---|---|---|---|
| 1 | `Script\*.bat` 檔案工作流 | `FileBat`（VB6 FileListBox）列 `*.bat`；選取載入 `BatScript`；`ReFS` 刷新；`newScriptFile2Gen` 建檔 | 無 `Script` 目錄、無檔案清單、無讀寫、無刷新；`script_text` 僅記憶體 | **完全沒有** |
| 2 | 新建腳本模板 | `chcp 65001`、`@echo off `、名稱/作者/日期、`rem` 提示、UTF-8 無 BOM、`Script\<name>.bat` | 無 | **完全沒有** |
| 3 | `BatScript` 編輯區 | 可編輯 `.bat`；載入時游標至文末；生成片段以 `SelectedText` 插入（取代選區/插於游標） | 有多行 `script_text`，但語義是「每行 adb shell」；無選區/游標插入 API | **部分（語義不同）** |
| 4 | 腳本執行器 | `SAR` → `File.WriteAllText` → `Process.Start(.bat)` → Windows `cmd.exe` 執行；可含任意批次語法、`set /a`、`goto`、`choice`、`rem`、`echo` | `Job::Script` 逐行 `adb -s <serial> shell <cmd>`；`#` 註解；40 秒逾時；遇錯即停；無 `cmd.exe`、無批次語法 | **部分（不同引擎）** |
| 5 | 保存並運行 | `SAR`（Main.cs:6253-6259）；沒有二次確認；SnackBar `已启动` | 無保存/無執行 `.bat`；只有「執行腳本」 | **完全沒有** |
| 6 | `AutoDelay` 開關 | `MaterialSwitch`；啟用時在片段後追加 1 秒 `choice` 塊；初始 disabled，選檔後啟用 | 無 | **完全沒有** |
| 7 | `keySimu2Gen` | 6 個片段：主頁 3、返回 4、多任務 187、鎖屏 26、截屏 `/system/bin/screencap -p /sdcard/screen.png`、靜音 164；`echo` 文案；`\r\n\r\n`；可選 1 秒延時；插入 `BatScript` | 8 個直接執行按鍵（3/4/187/26/24/25/91/66），直接 `Job::Shell`；無 164、無截屏生成、無鎖屏生成文案、無 `-s` 尾隨空格；不插入 | **部分（直接執行、無插入）** |
| 8 | `TouchSimuCtl` | 點擊 `input tap x y`；長按 `input swipe x y x y ms`；滑動 `input swipe x1 y1 x2 y2 ms`；三種都有 `echo`；「顯示/關閉指針位置」直接執行 `settings put system pointer_location  1/0` | 點擊/滑動直接執行；無長按、無毫秒欄（tap 無 duration，swipe 只有 50..3000）、無指針開關、不插入 | **部分（直接執行、無長按/指針）** |
| 9 | `runCtl2Gen` | 自訂延時 `choice /t <sec>`；`set var=0`/`set /a`/`If %var%==<n+1> goto  vv`/`echo 第 … 次循环`/`goto`/`:vv`；可選 1 秒延時 | 無 | **完全沒有** |
| 10 | `softSimu2Gen` | 啟動軟體（monkey）、啟動活動（`am start -n <pkg/activity>`）、強停（`am force-stop`）、卸載（`pm uninstall`）四種片段；`echo`；可選延時；插入 | 應用管理可立即執行 monkey/force-stop/uninstall；**無 `am start -n`、無插入、無 echo/延時** | **部分（立即執行，無活動/插入）** |
| 11 | `sysCtl2Gen` | 關機（`shell reboot -p`）、重啟（`shell reboot`）、Recovery（`adb reboot recovery`，**無 -s**）、Fastboot（`adb reboot fastboot`，**無 -s**）、發送字串（`input text "<text>"`，受限中文）；可選顯秒 bug | 顯示與系統頁有重啟/Bootloader/Recovery/EDL/關機（均帶 `-s`）；無 `input text`、無 `adb reboot fastboot`、無片段生成 | **部分** |
| 12 | `LongMsgBox` | 「提示」彈窗，`LoadData` 顯示 CPU 頻率表/APK 版本；`WipeApk` 關閉 | 無獨立長訊息彈窗（CPU 表內嵌；APK 資訊未見獨立彈窗） | **完全沒有** |
| 13 | `config` | 「软件设置」表單（讀 5 項、只寫回 2 項；未被開啟）；主介面 TabPage9 有等價設定 | Settings 已有 `allow_downgrade`、`clear_input`、`clear_output`、`start_page`；**缺 pushFilePath、showInfo、assHelp** | **部分** |
| 14 | `runCmd` | `SC`（`cmd /c` 同步）、`InputKeyevent`/`InputLongKeyevent`、`GetPkg`、`CurrentMode`、`CheckConnection`、`Msgbox2`、`SnackBar` | 直接 `adb.exe`（無 `cmd /c`）；`Job::Shell`/`AdbCommand`；無 `InputLongKeyevent`、無 `GetPkg` 等輔助；有 confirm/error/status | **部分（不同實作）** |
| 15 | `assHelp` 首次提示 | 進 TabPage6 首次「初次使用请观看视频教程」，開 B 站 BV1RS4y1D7zg 並寫回 | 無 | **完全沒有** |
| 16 | 分頁初始/停用狀態 | 進頁面先禁用編輯/助手/SAR；`BatScript.Text="未选择脚本"`；選檔才啟用 | 無選檔概念；編輯區永遠可用 | **完全沒有** |
| 17 | ADB 終端 clearI/clearO | 原版 TabPage9（Main.cs:6394-6414）與 Settings | Rust 已做（`clear_output` 執行前、`clear_input` 完成後） | **已大致對齊** |
| 18 | 應用管理/其他 | 原版有更多分頁 | Rust 已有概覽/應用/顯示/系統介面/電池/截圖/終端/設定等 | 不在本文件主要缺口內 |

---

## 8. 最關鍵的 10 個缺口

1. **整個 `.bat` 檔案工作流缺席**：沒有 `Script` 目錄、`*.bat` 清單、選取載入、`newScriptFile2Gen` 模板、UTF-8 無 BOM 檔案與 `SAR` 保存並運行（`File.WriteAllText` + `Process.Start`）。Rust 目前腳本只存在記憶體，離開即失。
2. **沒有「插入腳本」生成器與選區/游標語義**：原版所有助手按鈕寫 `Main.BatScript.SelectedText`（取代選取/插入游標），Rust 按鍵/觸控是直接 `Job::Shell`；`script_text` 沒有插入 API，也無「插入點」狀態。
3. **沒有 `runCtl2Gen`**：沒有自訂秒數的 `choice /t <sec>`，也沒有 `set`/`set /a`/`If %v%==… goto  vv`/`goto`/`:vv` 的循環骨架與循環內空白行語義。
4. **`keySimu2Gen` 未 1:1**：缺 `shell /system/bin/screencap -p /sdcard/screen.png` 的片段、缺 164 靜音（Rust 用 91）、缺鎖屏/其餘文案與尾隨空格；Rust 多了音量/Enter 直接執行。
5. **`softSimu2Gen` 未 1:1**：應用管理雖可 monkey/force-stop/uninstall，但不能產生「啟動活動」`am start -n <pkg>/<activity>` 的片段、不能插入編輯器、沒有 echo 文案與 1 秒延時。
6. **`sysCtl2Gen` 未 1:1**：沒有 `input text "<text>"`（含原版雙引號包覆、中文限制）；沒有無 `-s` 的 `adb reboot recovery` 與 `adb reboot fastboot` 片段（Rust 的 Recovery 在別頁且帶 `-s`，也沒有 fastboot 重啟）。
7. **`TouchSimuCtl` 未 1:1**：缺長按（`input swipe x y x y <ms>`）、點擊/滑動的毫秒欄與片段生成（Rust 只有 tap/swipe 直接執行、ms 限制 50..3000）、缺「顯示/關閉指針位置」（`settings put system pointer_location  1/0`，兩個空格）。
8. **沒有 `AutoDelay` 與 1 秒延時塊**，也沒有原版 `Main.CheckBox1`「显秒」誤用於 `sysCtl2Gen.SaveOne`、`TouchSimuCtl.SaveSwipe` 的耦合（复刻時要決定是否保留）。
9. **執行引擎不同**：Rust `Job::Script` 是逐行 `adb -s <serial> shell <cmd>`（trim、`#` 註解、40 秒逾時、遇錯即停、無 `cmd.exe`），原版是 Windows `cmd.exe` 執行 `.bat`（`chcp`、`echo`、`rem`、`set /a`、`goto`、`choice` 皆為 cmd 語法，可手寫任意批次）。把原版片段貼進 Rust 目前會當成 Android shell 命令而失敗。
10. **缺少設定/狀態**：`assHelp` 首次進頁面提示（B 站 BV1RS4y1D7zg 並寫回）、`pushFilePath`、`showInfo`；`TabPage6` 的「未選擇腳本」禁用狀態與選檔後才啟用；以及 `LongMsgBox` 通用長訊息彈窗。另：Rust 已有 `clear_input`/`clear_output`/`allow_downgrade`/`start_page` 與完整 adb 終端，因此不在缺口內。

---

## 9. 實作優先順序

### P0 — 先讓「生成 → 插入 → 存檔 → 以原版方式執行」閉環

1. **腳本文件與檔案儲存**：`ScriptStore`（`<exe>\Script`、`*.bat` 清單、讀寫 UTF-8 無 BOM、建立目錄、同名不覆寫規則與原版提示分離）。
2. **`.bat` 執行路徑**：`SAR` 等價物：儲存目前編輯區 → Windows ShellExecute 執行 `.bat`；保留現有 `Job::Script` 作為另一個「原生 ADB 執行」模式（UI 明示兩種模式）。
3. **編輯器插入語義**：取得並保存 `TextEditState` 的選區/游標，所有生成器寫入同一個 `insert_snippet()`（替換選取或插入游標，插入後游標移到片段結尾）。
4. **生成器純函式**：`keySimu2Gen`（6 個）、`TouchSimuCtl`（tap/長按/swipe + 指針開關）、`runCtl2Gen`（delay/loop）、`AutoDelay` 1 秒段。這一層用 golden tests 鎖定 `\r\n`、尾隨空格與文案。

### P1 — 補齊其餘生成器與新建對話框

5. `softSimu2Gen` 四操作（`monkey -p`、`am start -n`、`am force-stop`、`pm uninstall`）與 `pkg/activity` 提示切換。
6. `sysCtl2Gen`：關機/重啟/Recovery（無 `-s`）/Fastboot（無 `-s`）/`input text`（決定是否保留原版不轉義，或提供修正選項）。
7. `newScriptFile2Gen` 對話框：名稱/作者/時間（預設 now）/建立；模板與原版逐字節一致；同名檔處理（原版的「先彈完成、再 SnackBar 已存在」可做成可選行為）。
8. Script 分頁 UI：左側 `.bat` 清單 + 新建/刷新；右側編輯區 + 插入工具列 + 自動延時；未選腳本時 disabled 與 `未选择脚本`。

### P2 — 設定/輔助/狀態細節

9. `pushFilePath`、`showInfo`、`assHelp` 寫入 Rust `Settings`；首次進腳本分頁的 `assHelp` 提示與外部連結（是否自動開瀏覽器可做成設定）。
10. `LongMsgBox` 等價物（可滾動、唯讀、有可見關閉鈕）；可先接到 CPU 頻率表/APK 資訊。
11. `input text` 的實用性修正（Android `input text` 的空格 `%s`、非 ASCII 限制）：原版沒有處理；若做，請以明確開關與原版區分。

### P3 — 原版 bug、死控件與外觀

12. `Main.CheckBox1`（显秒）誤用要不要复刻：建議預設「與原版一致」但在 UI 上提示，或提供「修正模式」讓這兩處改用 `AutoDelay`。**切勿默默改成 AutoDelay 而沒有記錄**。
13. 死控件（`MaterialButton14`、`MaterialButton1`、`Timerpkg` 等）不建議實作；若做 1:1 UI 對位，可保留佔位但不要讓點擊有效。
14. Material 風格/圖示/簡體原文按鈕文字：屬視覺 1:1，非功能 P0。

---

## 10. 可重用的 Rust 設計建議

### 10.1 模組佈局（新增，不動既有 `adb.rs`/`jobs.rs` 的職責）

```
src/
  script/
    mod.rs         // ScriptDoc, ScriptStore, ScriptEngine
    template.rs    // newScriptFile2Gen 模板、延時/循環/各生成器純函式
    insert.rs      // 選區/游標插入與 undo 邊界
```
- `script/insert.rs` 不依賴 egui 型別（用 `(usize, usize)` 字元索引），方便單元測試；`ui.rs` 只做 `TextEditState` ↔ 字元索引的轉換。
- `script/template.rs` 全部是純函式（輸入裝置序號/參數/設定 → `String`），可直接 golden test。
- `ScriptStore` 只做檔案 I/O 與 shell 執行，不碰 UI。

### 10.2 核心型別與函式（建議簽名）

```rust
// script/mod.rs
pub struct ScriptDoc {
    pub name: String,          // 檔名（不含 Script\ 前綴）
    pub text: String,
    pub dirty: bool,
}

pub struct ScriptStore { pub dir: std::path::PathBuf }

impl ScriptStore {
    pub fn beside_exe() -> Result<Self, String>;          // exe_dir/Script；create_dir_all
    pub fn list_bat(&self) -> Result<Vec<String>, String>; // *.bat，排序
    pub fn read(&self, name: &str) -> Result<String, String>;
    pub fn write(&self, name: &str, text: &str) -> Result<(), String>; // UTF-8 無 BOM；CRLF 保留
    pub fn create(&self, name: &str, author: &str, created: &str) -> Result<ScriptDoc, String>; // 同名回 AlreadyExists
    pub fn launch(&self, name: &str) -> Result<(), String>; // Windows: ShellExecuteW("open") 或 cmd /C start "" "<path>"
}

// script/template.rs
pub const AUTO_DELAY: &str = "echo 延时1秒\r\nchoice /t 1 /d y /n >nul \r\n\r\n";

pub fn new_script(name: &str, author: &str, created: &str) -> String;
pub fn delay_block(seconds: &str) -> String;
pub fn loop_block(var: &str, count_text: &str) -> Result<String, String>;
pub fn key_block(dev: &str, key: KeyAction) -> String;
pub fn touch_tap(dev: &str, x: &str, y: &str) -> String;
pub fn touch_long_press(dev: &str, x: &str, y: &str, ms: &str) -> String;
pub fn touch_swipe(dev: &str, x1: &str, y1: &str, x2: &str, y2: &str, ms: &str) -> String;
pub fn soft_block(dev: &str, op: SoftOp, pkg: &str) -> String;
pub fn sys_block(dev: &str, op: SysOp, text: &str) -> String;
pub fn pointer_location_cmd(dev: &str, on: bool) -> String; // 直接執行用，兩個空格

// script/insert.rs
pub fn insert_at_selection(text: &mut String, selection: (usize, usize), snippet: &str) -> usize; // 回傳新游標字元索引
```

### 10.3 編輯器插入語義（egui）

1. 在 `ui_scripts` 畫編輯區時取得 `TextEditOutput.cursor_range: Option<CCursorRange>`（egui 的 cursor range 以**字元索引**表示）；把它存到 `self.script_cursor: Option<(usize, usize)>`（最小/最大 index）。若目前沒有焦點/選取，保留上一次的值；首次預設 `(text.chars().count(), 同值)`（等於檔尾，對齊原版載入後 `SelectionStart = Text.Length`）。
2. 使用者點助手按鈕時（按鈕在下一幀才處理），用保存的 `(start, end)` 呼叫 `insert_at_selection(&mut self.script_text, sel, &snippet)`。字元索引轉字節索引：
   ```rust
   fn char_to_byte(s: &str, char_idx: usize) -> usize {
       s.char_indices().nth(char_idx).map(|(i, _)| i).unwrap_or(s.len())
   }
   ```
3. 插入後把 `self.script_cursor = Some((new_pos, new_pos))`，並把焦点設定到編輯器（可用 `TextEditState::store` 設定 `CCursorRange`）；因為游標可能不在可見區，最後可讓編輯器自動捲動（`scroll_to_cursor`）。
4. 插入前把舊的 `script_text` 壓入 undo 堆疊（或使用 egui 的 undoer），讓 Ctrl+Z 能還原整個片段。
5. **第一次 `SelectedText =` 後再追加延時塊**：用兩次 `insert_at_selection`（先片段、再用回傳的新游標位置插延時塊），即與原版行為一致；若使用者原本有選取，第一次取代它，第二次緊接在片段後。

> 簡化方案：若覺得保存 selection 太複雜，至少要做到「所有生成器都插入到 `script_text` 的目前游標或檔尾」，不要像現在那樣直接執行。否則「先組合腳本再執行」的原版工作流無法成立。

### 10.4 `.bat` 執行與原生 ADB 模式並存

- 新增 `enum ScriptEngine { Bat, NativeShell }`：
  - `Bat`（原版 1:1）：`ScriptStore::write` → `launch`（Windows ShellExecute；`FileBat` 中的 `.bat`）。內容為任意 cmd 語法；不經 `adb.rs`。
  - `NativeShell`（Rust 現有）：把目前文字當逐行 `adb shell` 命令，走現有 `Job::Script`（保留 `#` 註解、delay_ms、40 秒逾時、遇錯即停）。
- UI 用明確標籤（例如「執行（.bat / cmd.exe）」與「原生 ADB 模式」），預設值建議 `Bat`（若要 1:1）；原生模式保留給不想開 cmd 的場合。
- 若只做原生模式而把生成器改成產生 shell 行，會失去 `choice`/`set /a`/`goto`/`echo`/`chcp`，且與原版產物不相容；不建議。
- Windows 執行 `.bat` 的等價寫法：`ShellExecuteW(null, "open", path, null, exe_dir, SW_SHOWNORMAL)`；或 `Command::new("cmd").args(["/C", "start", "", &path])`（注意 `start` 第一個參數是視窗標題，需空字串）。`std::process::Command` 直接 `Command::new(&path)` 在 Windows 上也可由 `CreateProcess` 執行 `.bat`，但會走 `cmd.exe` 且不開新視窗；為求與 `Process.Start` 一致（新視窗、Shell 關聯），用 ShellExecute。

### 10.5 設定與相容性

在 `Settings` 補：
```rust
#[serde(default)] pub push_file_path: String, // 預設 "/sdcard/"
#[serde(default = "default_true")] pub show_info: bool,   // 原版 MySettings 預設 True
#[serde(default)] pub ass_help_seen: bool,                 // 預設 false；對應 assHelp
#[serde(default)] pub auto_delay: bool,                    // 若想让 AutoDelay 跨会话保留（原版不保存，可选）
#[serde(default)] pub last_script: Option<String>,         // 可選，原版不保存
```
- 既有 `clear_input`/`clear_output`/`allow_downgrade`/`start_page` 已存在，不要重複造欄位；注意 JSON 欄位名稱與語義對應（見 §6.4）。
- `push_file_path` 目前 Rust 沒有 ADB push；若只做 1:1 設定項，先存值、保留給未來 push。
- `show_info` 原版 `Main` 未實際使用（只在 config 讀）；Rust 可先保留欄位不接 UI，或接到「右側手機資訊」面板。

### 10.6 測試清單（script/ 模組）

1. `new_script("測試", "me", "2026/12/31 4:15:00")` 逐字節等於 §2.1 模板（含 `@echo off ` 尾隨空格、`\r\n\r\n` 結尾）。
2. 每個 `key_block` 的 `adb -s`、keyevent 後的尾隨空格、`echo` 文案（`模拟主页键`/`返回键`/`多任务`/`锁屏`/`截屏`/`静音`）逐字節比對。
3. `touch_long_press` 的 `input swipe x y x y ms` 與 echo `点击：x y，持续 ms 毫秒`（不是「長按」）；`touch_swipe` 的 echo 文案。
4. `soft_block` 四個操作：`monkey -p … -c android.intent.category.LAUNCHER 1`、`am start -n`、`am force-stop`、`pm uninstall`，以及 echo 文案（`启动活动：`、`强制停止：`、`卸载软件：`）。
5. `sys_block`：關機/重啟帶 `-s`、Recovery/Fastboot **不帶 `-s`**、`input text "<text>"` 原樣引號包覆。
6. `loop_block("n", "5")` 逐字節等於 §2.3 片段（`goto  nn` 兩個空格、`goto n` 一個空格、`num=6`）；`loop_block("n", "")` 的結果（`num=1`）；非數字回 `Err`；負數回 `Err`（若決定修正原版無限迴圈）。
7. `AUTO_DELAY` 逐字節：`echo 延时1秒\r\nchoice /t 1 /d y /n >nul \r\n\r\n`（`>nul` 後空格）。
8. `ScriptStore::create`：同名不覆寫；UTF-8 無 BOM（讀回位元組前 3 個不是 `EF BB BF`）；CRLF 保留；`list_bat` 只列 `.bat`。
9. `insert_at_selection`：無選取（start==end）插入；反向選取（start>end）正規化；非 ASCII（CJK、emoji）游標索引轉換不切斷 UTF-8；插入後回傳新游標。
10. `Job::Script` 既有測試維持；`fake-adb` 整合測試可用「模擬原生模式」驗證，`.bat` 模式改以 `cmd.exe` 執行測試用 `.bat`（可選，僅 Windows）。

### 10.7 其他注意

- **不要改動 `src/`、`tests/`**：本文件只是規格；實作者可依 §10 新增模組，但需先與其他同時修改 `ui.rs` 的工作流協調（目前 `git status` 顯示 `ui.rs`、`adb.rs`、`jobs.rs`、`model.rs` 已 M）。
- **Windows 專屬**：`.bat` 執行與 `choice.exe` 只在 Windows；若 Rust 要跨平台，非 Windows 可退回 `NativeShell` 或模擬 `choice` 的 `thread::sleep`（但就不是 1:1）。
- **UTF-8**：Rust 寫檔用 `std::fs::write`（UTF-8 無 BOM），`String` 已是 UTF-8；行尾若要與原版逐位元組一致，生成片段用 `\r\n` 並保留所有尾隨空格。

---

## 11. 附錄

### 11.1 `Main.cs` 行號索引（本文件引用）

| 符號/事件 | 行號 |
|---|---|
| `Main_Load` | 4699 起（裝置清單 4731-4734；預設頁 4735-4737） |
| `Main_Load2` | 4930-4934 |
| `TabControl1_SelectedIndexChanged` | 4936-5036；`case 6` 4999-5021 |
| `case 6` 首次提示 | 5002-5008 |
| `case 6` FileBat/停用/初始文字 | 5009-5020 |
| `FileBat_SelectedIndexChanged` | 7084-7107 |
| `NewScript_Click` | 7109-7112 |
| `ReFS_Click` | 7114-7117 |
| `SAR_Click` | 6253-6259 |
| `TouchSimu_Click` | 6270-6273 |
| `ScriptSimu_Click` | 6275-6278 |
| `BtnSimu_Click` | 6280-6283 |
| `SysSimu_Click` | 6285-6288 |
| `SoftSimu_Click` | 6290-6293 |
| `TabPage6_Click` | 7080-7082 |
| `TabPage6` 控件掛載 | 9411-9418；Card10 9448-9459；Card9 9529-9536；Card8 9571-9578 |
| `MaterialButton14` 定義/掛載 | 2313-2314 / 9413（無事件） |
| `CheckBox1`（显秒）宣告 | 1656-1657；使用 5796-5803；TabPage3 掛載 8612 |
| `AutoDelay` 宣告 | 2306-2307 |
| `FileBat` 宣告 | 249-250 |
| `BatScript` 宣告 | 4293-4294 |
| `ConnDevice` 宣告 | 2714 |
| 硬體按鍵直接執行 | 6147-6196（`runCmd.InputKeyevent`/`InputLongKeyevent`） |
| `ShowFreqTable` | 7119-7138 |
| `InfoApk_Click`（LongMsgBox） | 5524-5540 |
| `MaterialSwitch1_CheckedChanged`（AllowDg） | 6362-6373 |
| `MaterialButton6_Click`（RePathOnPhone） | 6375-6379 |
| `commandText_Click`（ADB 終端 clearI/clearO） | 6388-6416 |
| `ClearInput_CheckedChanged` / `ClearOutput_CheckedChanged` | 6425-6449 |

### 11.2 輔助表單行號索引（本文件引用）

| 表單 | 關鍵行號 |
|---|---|
| `newScriptFile2Gen.cs` | Load 254-257；Click 259-272；模板 261；path 262；Msgbox 263；exists 264-267；write 269；Refresh 270 |
| `keySimu2Gen.cs` | Home 391-399；Back 401-409；Mul 411-419；LS 421-429；SC 431-439；Mute 441-449；Load 451-455；控件文字 255/273/291/309/327/345/363 |
| `runCtl2Gen.cs` | LoopOK 348-357；DelayOK 359-363；Load 365-369；控件 171/182/191/219/236/256/290/302 |
| `softSimu2Gen.cs` | SaveOne 222-261；SelectedIndexChanged 263-273；Load 275-277；控件 149/165/199 |
| `sysCtl2Gen.cs` | Button1 453-457；Button4 459-463；Button3 465-469；Button2 471-475；SaveOne 477-485；Load 487-491；控件 275/294/313/332/360/368/386/401/419 |
| `TouchSimuCtl.cs` | Load 655-661；SaveOne 663-681；SaveSwipe 683-691；SelectedIndexChanged 693-703；ShowTouch 705-709；HideTouch 711-715；控件 290/318/346/374/402/430/458/486/513/521/535/558/577/596 |
| `LongMsgBox.cs` | WipeApk 179-182；Load 184-186；控件 116/134/174 |
| `config.cs` | Load 346-353；CheckBox1 355-366；CheckBox2 368-379；CheckBox4 381-383；TextBox1 385-387；Button1 389-391；控件 251/257/264/274/280/291/313/320/335 |
| `runCmd.cs` | SC 18-34；JumpWeb 36-43；InputKeyevent 45-48；InputLongKeyevent 50-53；GetPkg 55-87；CurrentMode 89-97；Msgbox2 104-107；SnackBar 109-112；CheckConnection 119-140 |

### 11.3 Rust 現況行號索引（04:16 快照）

| 符號 | 行號 |
|---|---|
| `TABS` | `ui.rs:10-21`（`Scripts` 索引 5） |
| `Settings` | `ui.rs:37-57` |
| `config_path` / `load_settings` / `save_settings` | `ui.rs:53-77` |
| `ui_scripts` | `ui.rs:1986-2129` |
| 腳本編輯/執行 | `ui.rs:2009-2041` |
| 按鍵模擬（8 鍵） | `ui.rs:2054-2079` |
| 觸控模擬（tap/swipe） | `ui.rs:2082-2125` |
| 腳本 `Job::Script` | `jobs.rs:352-392` |
| `shell_action` | `adb.rs:211-220` |
| `ui_terminal` | `ui.rs:2176-2241` |
| `clear_input` 成功/失敗 | `ui.rs:827-829` / `863-865` |
| `clear_output` 執行前 | `ui.rs:2204-2206` |
| `ui_settings` | `ui.rs:2243-2374` |
| `allow_downgrade` 用於安裝 | `ui.rs:1495` |
| 快速操作／重啟 | `ui.rs:1245-1263`；`ask_reboot` 1266-1278 |
| 應用管理 | `ui.rs:1280` 起（monkey 1380、force-stop 1391、disable-user 1415、uninstall 1439/1451） |

### 11.4 常用命令格式（可複製）

```bat
:: 原版新腳本模板（<...> 由使用者填）
chcp 65001
@echo off 
echo 脚本名称[<name>]
echo 作者[<author>]
echo 创建日期[<time>]

rem ======= 请从以下位置开始编辑脚本 =======

:: 1 秒自動延時塊（AutoDelay）
echo 延时1秒
choice /t 1 /d y /n >nul 

:: 自訂延時（runCtl2Gen.DelayOK）
echo 延时<sec>秒
choice /t <sec> /d y /n >nul 

:: 循環骨架（v=n, count=5 → num=6）
set n=0
:n
set /a n+=1
If %n%==6 goto  nn
echo 第 %n% 次循环

goto n
:nn
```

> **文件結束**。本文件只新增於 `gaoji-toolkit-rs/notes/forms_spec.md`，未修改任何 `src/`、`tests/` 或原版檔案。


