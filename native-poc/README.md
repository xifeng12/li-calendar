# li-calendar-native (Issue #3 Phase 1 PoC)

Windows-only **native** calendar host for architecture validation.

## What it is

- Single-process Win32 message loop + `Shell_NotifyIcon` tray
- Optional taskbar clock takeover (registry clock text + `WH_MOUSE_LL`, adapted from original `src-tauri` hooks, **no Tauri**)
- On-demand Direct2D/DirectWrite **month popup** (42 cells, today/selection, month prev/next) — **destroyed on hide**
- Optional **desktop calendar** (Progman parent, no-activate, draggable) via Direct2D
- **Does not** load WebView2 / Tauri / Node / React

## What it is not (deferred to phase 2)

Full lunar engine oracle parity, 宜忌/调休, settings UI rewrite, autostart, themes, installer, macOS/mobile.

Calendar captions mix real Gregorian layout with **sample** lunar/festival strings (see `src/calendar/mod.rs`); not claimed as full oracle-zero-diff.

## Architecture choices

- Reference **Argus** / **Arke** for host lifecycle ideas only (AGPL — **no source copied**). Notes: `issue3-native-poc-evidence/refs/ARCHITECTURE-NOTES.md`.
- **GPUI** (Apache-2.0, Windows-capable) evaluated; phase-1 popup uses **Win32+Direct2D** to share one graphics stack with desktop and keep **zero GPU context in tray-idle**. Documented in `PHASE1-REPORT.md`.

## Build (Windows)

```bat
call VsDevCmd.bat -arch=x64
set CARGO_TARGET_DIR=F:\github\rili\issue3-native-poc-evidence\builds\native-target
cd native-poc
cargo build --release
```

Or: `F:\github\rili\issue3-native-poc-evidence\build-native.cmd`

## Tray menu

- 打开月历
- 显示/隐藏桌面日历
- 启用/禁用任务栏时钟
- 退出（restores clock registry + unhooks）

Config: `%APPDATA%\li-calendar-native\config.json`
