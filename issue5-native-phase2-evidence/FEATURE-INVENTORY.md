# Issue #5 — Original Windows feature inventory (migrate checklist)

Frozen PoC: `639efd4`  
Original baseline: `c742501`  
Date: 2026-12-18

## Calendar data

| Item | Original source | Phase2 target |
|---|---|---|
| 42-cell Mon-first grid | `calendarMonthUtils.ts` | Rust month model |
| Lunar day / leap month | `lunar-typescript` | `tyme4rs` LunarDay |
| Jieqi priority caption | `calendarCellModel.ts` | same priority |
| Solar+lunar festivals | `calendarFestivals.ts` | tyme festivals + memorial layer |
| 休/班 badges | `HolidayUtil` | `LegalHoliday` |
| Footer festivals / 宜忌 / countdown | Footer + hooks | D2D footer |
| Header lunar detail | `CalendarHeader.tsx` | D2D header |

## System / UI

| Item | Original | Phase2 |
|---|---|---|
| Tray + popup destroy-on-hide | Tauri + PoC | keep + harden |
| Taskbar clock formats | `trayClockEnum` + registry | presets + restore |
| Desktop widget + position | liConfig | native config + import |
| Theme light/dark | liConfig | D2D palettes |
| Settings | React forms | native settings HWND |
| Autostart | Tauri plugin | Win32 Run key |
| Pin / transparency | liConfig | pin + optional alpha |

## New

| Item | Spec |
|---|---|
| Weather icons | Open-Meteo, settings-gated |
| 12/24 dual events + short transition | 长津湖纪念日 + 平安夜 |

## Status key for PHASE2-REPORT

PASS / FAIL / BLOCKED per row after validation.
