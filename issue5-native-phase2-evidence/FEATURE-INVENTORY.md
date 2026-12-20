# Issue #5 — Original Windows feature inventory (migrate checklist)

Frozen PoC: `639efd4`  
Original baseline: `c742501`  
Updated: 2026-12-18 (FAIL review fix pass)

## Calendar data

| Item | Original source | Phase2 | Status |
|---|---|---|---|
| 42-cell Mon-first grid | `calendarMonthUtils.ts` | Rust month model | **PASS** |
| Lunar day / leap month | `lunar-typescript` | `tyme4rs` (+ 冬月/腊月 caption) | **PASS** |
| Jieqi priority caption | `calendarCellModel.ts` | same priority; tooltip dedupe | **PASS** |
| Solar+lunar+western festivals | `calendarFestivals.ts` | tyme + western supplements | **PASS** (oracle 0/6) |
| 休/班 badges | `HolidayUtil` | `LegalHoliday` | **PASS** |
| Footer festivals / 宜忌 / countdown | Footer + hooks | D2D footer | **PASS** |
| Header lunar detail | `CalendarHeader.tsx` | D2D header | **PASS** |
| Memorial layer (非 oracle 字段) | Issue #5 new | `memorial.rs` | **PASS** |

## System / UI

| Item | Original | Phase2 | Status |
|---|---|---|---|
| Tray + popup destroy-on-hide | Tauri + PoC | keep + harden | **PASS** |
| Taskbar clock formats | `trayClockEnum` + registry | presets + restore | **PASS** |
| Desktop widget + position | liConfig | native config + import | **PASS** |
| Theme light/dark | liConfig | D2D palettes | **PASS** |
| Settings | React forms | native settings HWND | **PASS** |
| Calendar pin | `calendarPinned` | settings + WS_EX_TOPMOST | **PASS** |
| Window effect | blur/acrylic/mica… | DWM SYSTEMBACKDROP + blur fallback | **PASS** |
| Autostart | Tauri plugin | Win32 Run key | **PASS** |
| Month nav (no deadlock) | UI | Mutex fix + async weather | **PASS** |

## New

| Item | Spec | Status |
|---|---|---|
| Weather icons | Open-Meteo, settings-gated, D2D icons | **PASS** |
| 12/24 dual events + short transition | 长津湖 + 平安夜, finite fade | **PASS** (visual ack on trial) |
