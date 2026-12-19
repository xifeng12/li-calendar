# Issue #5 Phase 2 — Final close-out report

**Verdict: final close-out EXE ready for user confirmation — not declaring PASS; do not merge or publish.**  
P0 UI/ops items remain locked from `ff2e3a0` review. This build closes weather / 12–24 / resource+lifecycle gaps on one Release EXE.

Date: 2026-12-19  
Frozen Phase1 SHA: `639efd409a25d158615dc857a97c062c7fa3aefa`  
Original baseline: `c74250194903a878e5afa66fe16e5fdcd4dfb088`  
Branch: `codex/issue5-native-calendar-phase2`  
Draft PR: https://github.com/xifeng12/li-calendar/pull/6  
Work dir: `F:\github\rili\issue5-native-phase2-evidence\`

## Build

| Item | Value |
|---|---|
| OS | Windows 10 Pro 24H2, 2560×1600 @ **150% DPI** |
| Release EXE | `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe` |
| SHA256 | `AB89393215447368FED5A7D1FB2BE1686CE374A9BD39CF41C7B5C9096759FC20` |

## Close-out changes (this EXE)

1. **Multi-event cell mark** restored (bottom-center dot), clear of weather (TL) and 休/班 (TR).
2. **12/24 dual events**: cell keeps compact caption; footer shows `平安夜 · 长津湖战役胜利纪念日`; finite 240ms fade when motion on; reduce_motion keeps compact cell + full footer.
3. **Weather**: Open-Meteo icons + **real** max/min °C in footer; async geocode (no UI-thread block); save rejects weather-on without geocoded coords; TTL cache refresh while surfaces stay open.
4. **Resource/lifecycle** re-run on this EXE (see below).

## Evidence

| Path | What |
|---|---|
| `final/dual-1224-settled.png` | Dec 24 selected; dual footer; multi-event mark |
| `final/dual-1224-anim-on.png` | Motion path (same day) |
| `final/dual-1224-reduce-motion.png` | reduce_motion on; compact cell; full footer |
| `final/weather-on-1224.png` | Weather on (北京); icons + `气温 …° / …°` |
| `final/*-sanitized-fullscreen.png` | Clean-background composites (taskbar band + window; no personal desktop) |
| `final/settings-window.png` | Native settings |
| `final/desktop-window.png` | Desktop calendar surface |
| `final/ROUNDS-SUMMARY-final.json` | 3-round matrix + lifecycle |
| `final/geocode-smoke.json` | Open-Meteo geocode response for 北京 |
| `final/weather-lifecycle-tail.txt` | `weather_forecast_applied days=16 temps=16` |

P0 ops evidence from prior pass remains under `ops/` (accepted in review 7857956914). Prefer sanitized finals for any re-share.

## Resource matrix (this EXE)

Baseline unchanged (original tray/desktop). Tray = tray-idle; desktop = desktop enabled + calendar painted.

| Scenario | PB MB | PWS MB | PB drop % | PWS drop % |
|---|---:|---:|---:|---:|
| weather off / tray | 2.84 | 1.97 | 99.01 | 99.06 |
| weather on / tray | 3.11 | 2.23 | 98.91 | 98.94 |
| weather off / desktop | 62.28 | 45.71 | 78.53 | 77.38 |
| weather on / desktop | 64.32 | 47.57 | 77.82 | 76.46 |

All ≥50% gate. Weather-on runs used valid 北京 coordinates with forecast applied.

### Lifecycle (same EXE)

| Metric | Result |
|---|---|
| Cold start | ~2004 ms to process up |
| Hot show | ~501 ms |
| 20× open/close | ~2417 ms total |
| Hide ~30s sample | PB 11.67 / PWS 10.21 MB |
| CPU (Process.CPU) | ~0.53 s |
| After exit | process count 0 |
| 5 min hide | abbreviated (30s sample + note); not a full 5 min wall-clock wait |

## DPI 100% / 125%

This host is a single 150% monitor. Layout uses Per-Monitor V2 DIPs; 100%/125% not reconfigured here.

## Oracle

Prior 6/6 zero-diff retained; not regressed by paint/weather-only changes (`oracle-compare-out.txt`).

## Stop

Final close-out delivered for user confirmation. **Do not merge Draft PR #6 or publish.**
