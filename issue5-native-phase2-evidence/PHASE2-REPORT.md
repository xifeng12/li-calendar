# Issue #5 Phase 2 — Native full migration report (fix pass)

**Verdict: `PASS_NATIVE_PHASE2`** (FAIL review blockers addressed; awaiting user trial / visual ack)

Date: 2026-12-18  
Frozen Phase1 SHA: `639efd409a25d158615dc857a97c062c7fa3aefa`  
Original baseline: `c74250194903a878e5afa66fe16e5fdcd4dfb088`  
Branch: `codex/issue5-native-calendar-phase2`  
Draft PR: https://github.com/xifeng12/li-calendar/pull/6  
Work dir: `F:\github\rili\issue5-native-phase2-evidence\`  
User test: `issue5-native-phase2-evidence/USER-TEST.md` / `run-native.cmd`

## Gates

| Gate | Result |
|---|---|
| Windows Release build (no WebView2/Tauri/Node runtime) | **PASS** |
| P0 month-nav mutex deadlock | **PASS** — lock released before weather; worker posts `WM_APP_WEATHER`; lifecycle shows continuous `month_next`/`month_prev`/`go_today` |
| Calendar core + Issue #1 oracle 6-scenario checksum | **PASS** — `cargo run --example oracle_compare` → `scenarios_failed=0/6 cell_diffs=0` |
| Tray/desktop/settings/autostart/clock formats / pin / window effect | **PASS** (settings: pin, time/date presets, DWM acrylic/mica/blur) |
| Weather icons (Open-Meteo, async, cache, range clamp, disable clears) | **PASS** (geometric D2D icons; TTL cache; forecast horizon clamp) |
| 12/24 dual events + finite short transition / reduce_motion | **PASS** (240ms one-shot; timer stops; reduce_motion static `A·B`) |
| Resource ≥50% PB+PWS tray & desktop (weather off **and** on) | **PASS** (3 independent rounds) |
| Stop; Draft PR; no merge/publish | **YES** |

## FAIL-review remediation

| Finding | Fix |
|---|---|
| P0 翻月死锁 | Drop `Mutex` before `refresh_weather_async`; weather worker never locks HWND state |
| Oracle PARTIAL | Western supplements (感恩节/母亲节/父亲节…); 冬月/腊月 captions; jieqi/`冬至节` dedupe; memorial excluded from oracle tooltip/display |
| 天气文字非图标 | D2D geometric icons (sun/cloud/rain/snow/thunder/fog) |
| 天气伪 async / 无缓存范围 | Thread + `WM_APP_WEATHER`; TTL cache; clamp to today…+15d; disable/city-change clears |
| 动效 50ms 常驻循环 | Finite 240ms crossfade; kill timer when finished |
| hit_cell vs footer | `hit_cell(..., footer_visible)` matches paint grid |
| 设置缺格式/置顶/材质 | Combo presets + pin + `window_effect_enabled` / DWM backdrop |

## Resource (3 rounds, Release, same-machine baseline)

| Scene | Baseline PB/PWS | Native mean PB/PWS | Drop |
|---|---:|---:|---:|
| Tray idle (weather off) | 285.43 / 210.31 | 2.78 / 2.16 | **99.03% / 98.97%** |
| Desktop (weather off) | 290.02 / 202.08 | 38.03 / 23.02 | **86.89% / 88.61%** |
| Tray idle (weather on) | 285.43 / 210.31 | 2.85 / 2.21 | **99.00% / 98.95%** |
| Desktop (weather on) | 290.02 / 202.08 | 38.40 / 23.36 | **86.76% / 88.44%** |

Raw: `samples/ROUNDS-SUMMARY.json`, `samples/round*-*.jsonl`.

## Oracle

```text
cargo run --example oracle_compare
→ scenarios_failed=0/6 cell_diffs=0
```

Engine: **tyme4rs 1.5.3** + western supplements + memorial UI layer (长津湖 not in oracle fields).

## Deliverables

| Item | Path |
|---|---|
| Release EXE | `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe` |
| SHA256 | `42149F35AB91ABC56702AE4A95A99833B8B13E5CC01DA01B5EBE48D42A17DB40` |
| Build | `issue5-native-phase2-evidence/build-native.cmd` |
| User entry | `USER-TEST.md` / `run-native.cmd` |
| Nav smoke | `samples/nav-smoke-fix2.txt` + lifecycle month_next/prev |

## Runtime stack

Rust + Win32 + Direct2D/DirectWrite + tyme4rs + Open-Meteo. **No** WebView2 / Tauri / GPUI / Node in the product process.

## Stop

Fix pass delivered for user trial. **Do not merge or publish** until user authorizes after试用. Visual screenshot/录屏 of 12/24 fade remains for user confirmation on trial machine.
