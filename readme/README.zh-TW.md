<div align="center">

<img src="../resources/logo.svg" width="112" height="112" alt="Argus Nexus 標誌">

# Argus Nexus

**快速、現代、資訊豐富的 Windows 工作管理員**

基於 Argus 0.8.0 的獨立衍生專案，由 **worlt** 維護。

[簡體中文](../README.md) · **繁體中文** · [English](README.en.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Français](README.fr.md) · [Русский](README.ru.md)

[Nexus 新增功能](#argus-nexus-新增功能) · [記憶體實測](#單機記憶體實測) · [Argus 上游](https://github.com/Ray-lea/Argus) · [下載](#下載) · [文件](#文件) · [官網](https://argus-nexus-silk.vercel.app)

</div>

Argus Nexus 延續 Argus 的核心功能，並獨立維護 Nexus 的介面、更新與發行內容。上游 Argus 的下載、網站、社群與簽章安排，請前往 [Argus 上游專案](https://github.com/Ray-lea/Argus)。

## Argus Nexus 新增功能

### 極輕量背景模式

主視窗隱藏後回收介面資源，同時保留已啟用的背景監控。可從設定、托盤快捷面板或系統托盤選單切換。

### Argus 資料匯入與歷程快照

匯入前可預覽並選擇設定與介面偏好。來源檔案保持不變，匯入可復原。歷程快照可在應用程式內唯讀查看與管理。

### Nexus 安裝身份與任務列監控

安裝主程式使用 `ArgusNexus.exe`，並保留既有 `argus.exe` 啟動入口的相容性。任務列監控新增**功耗**與**充電功率**，充電為正數，放電為負數。

### 檔案占用查詢

按 Ctrl+L 或點選頁面列的鎖形按鈕，輸入檔案或資料夾路徑以尋找占用程序。支援多種常見貼上格式，也可確認後批次結束可結束的程序。

## 單機記憶體實測

同一台電腦的測試中，普通模式約 101.9 MB，極輕量模式約 12.5 MB。實際數值會因硬體、驅動程式與監控項目而變化。

| 普通模式 | 極輕量模式 |
| --- | --- |
| <img src="../docs/images/nexus/memory-normal-mode.png" width="100%" alt="Argus Nexus 普通模式記憶體用量"> | <img src="../docs/images/nexus/memory-ultra-lightweight.png" width="100%" alt="Argus Nexus 極輕量模式記憶體用量"> |

## Argus 上游基線

程序、效能、歷程記錄、檔案占用、服務、啟動項目、網路連線與硬體資料等核心能力，來自 [Ray-lea/Argus](https://github.com/Ray-lea/Argus)。

## 下載

從 [GitHub Releases](https://github.com/worlt/argus-nexus/releases/latest) 下載 Nexus 的安裝程式或免安裝版本。

## 文件

詳細文件目前以簡體中文為主，涵蓋快速開始、硬體支援、開發、架構與已知問題。

## 系統需求

Windows 10 22H2 或更新版本，支援 x64 或 ARM64，並具備支援 DirectX 11 的圖形裝置與驅動程式。請參閱[硬體與系統支援](../docs/guide/hardware-data.md)。

## 授權

Argus Nexus 依 [AGPL-3.0-or-later](../LICENSE) 發布。來源與版權資訊見 [NOTICE.md](../NOTICE.md)。
