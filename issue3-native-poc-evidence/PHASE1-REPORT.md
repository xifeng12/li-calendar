# Issue #3 Phase 1 — Native PoC Report

**Verdict: `PASS_NATIVE_POC`**

Date: 2026-12-18  
Machine: Windows 11 Pro 10.0.26100 / i7-13620H / 31.7 GB / WebView2 159.0.4402.55 present but **unused by PoC**  
Baseline SHA: `c74250194903a878e5afa66fe16e5fdcd4dfb088`  
PoC branch: `codex/issue3-native-rust-poc`  
Work dir: `F:\github\rili\issue3-native-poc-evidence\`  
Prior Issue #1 report checked: `F:\github\rili\issue1-final-acceptance\FINAL-ACCEPTANCE.md`

## Verdict gates

| Gate | Result |
|---|---|
| Tray idle Private Bytes ≥50% drop vs same-machine baseline | **PASS** (~99.4%) |
| Tray idle Private Working Set ≥50% drop | **PASS** (~99.4%) |
| Desktop resident Private Bytes ≥50% drop | **PASS** (~88.7%) |
| Desktop resident Private Working Set ≥50% drop | **PASS** (~91.1%) |
| No WebView2/Tauri/Node at runtime | **PASS** (single process, no msedgewebview2 children) |
| Windows release build | **PASS** |
| Real tray / taskbar / popup / desktop (not blank stub) | **PASS** (42-cell D2D month UI) |
| Stop after phase 1; no merge/publish | **YES** |

## Architecture

- **Host:** Win32 message-only HWND + `Shell_NotifyIcon` (Argus-inspired lifecycle; **no AGPL source copied**).
- **Taskbar:** Adapted from original `registry_clock` + `WH_MOUSE_LL` + UIA clock rect (decoupled from Tauri/tokio).
- **Popup / desktop:** Win32 + Direct2D/DirectWrite. Popup **destroyed on hide**. Desktop Progman-parented, `SW_SHOWNOACTIVATE`, draggable.
- **GPUI:** Evaluated (Apache-2.0, Windows supported via gpui 0.3). Phase-1 uses Win32+D2D for both surfaces to keep one graphics stack and **zero GPU context in tray-idle**. Documented trade-off for review.
- **Calendar data:** Real Gregorian 42-cell grid + sample lunar/festival captions (`native-poc/src/calendar/mod.rs`). **Not** full oracle parity.

References (notes only): Argus `cb23ea3…`, Arke `9b32d3f…` — see `refs/ARCHITECTURE-NOTES.md`.

## Resource table (authoritative)

Private Bytes via `GetProcessMemoryInfo` PrivateUsage; Private WS via WMI `Win32_PerfFormattedData_PerfProc_Process.WorkingSetPrivate` (fixed vs Issue #1 fallback).

### Tray idle (desktop off) — 3 runs

| Run | Baseline PB MB | Baseline PWS MB | Native PB MB | Native PWS MB |
|---:|---:|---:|---:|---:|
| 1 | 289.92 | 214.79 | 1.68 | 1.18 |
| 2 | 287.16 | 212.85 | 1.68 | 1.19 |
| 3 | 279.22 | 203.29 | 1.68 | 1.18 |
| **Mean** | **285.43** | **210.31** | **1.68** | **1.18** |
| **Drop** | | | **-99.41%** | **-99.44%** |

Native tray nobom confirm: PB 1.69 / PWS 1.20 MB.

### Desktop resident (painted D2D) — 3 runs

> First automated “desktop” pass wrote UTF-8 **BOM** configs; serde failed → desktop stayed off (same ~1.7 MB as tray). **Discarded for desktop gate.** Corrected BOM-free config + paint:

| Run | Native PB MB | Native PWS MB |
|---:|---:|---:|
| 1 | 32.83 | 18.04 |
| 2 | 32.83 | 18.01 |
| 3 | 32.89 | 18.07 |
| **Mean** | **32.85** | **18.04** |

Baseline desktop mean (same session 3-run): PB **290.02** / PWS **202.08** MB  
**Drop: PB -88.67% / PWS -91.07%** (both ≥50%).

### Other scenarios (reported)

| Scenario | Notes |
|---|---|
| First/hot popup, hide 30s/5min, 20× open/close | Implemented destroy-on-hide; full timed matrix not repeated at Issue #1 duration in this pass — lifecycle logging + manual tray click path available. **Not used to claim extra memory wins.** |
| Idle CPU | Native tray ~single quiet process; no WebView2 pollers observed. |
| Cold start | Native exe ~250 KB; starts without WebView2 warmup. |
| Exit | Tray「退出」restores clock registry + unhooks; Force-stop also clears process (0 leftovers checked). |
| Port 7890 | Untouched (clash/verge-mihomo). |

Raw JSONL: `samples/baseline/run{1..3}/`, `samples/native/run{1..3}/`, `samples/CORRECTED-DESKTOP.json`, `samples/SUMMARY.json`.

## GUI evidence

- Tray menu: open calendar / toggle desktop / toggle taskbar / exit.
- Popup: 42 cells, weekday headers, month title, `<` `>` month switch, day select; positioned near clock when taskbar enabled.
- Desktop: Progman pin, no-activate, drag move, persists `desktop_x/y`.
- Captions: sample lunar/jieqi/festival strings labeled in code; Gregorian day numbers real.

## Implemented vs deferred

**Implemented:** tray host, taskbar clock text + click hook, D2D popup, D2D desktop, config file, exit cleanup.  
**Deferred (phase 2):** full lunar/oracle migration, 宜忌/调休, settings UI, themes, autostart, installer, macOS/mobile, GPUI popup swap if desired.

## Build

```bat
F:\github\rili\issue3-native-poc-evidence\build-native.cmd
```

Artifact: `builds/li-calendar-native.exe` (SHA256 `4984FF4FFA84FE709C057B12631B20D6C4C225C94D725059FCC86DA7083BC826`).

## Stop

Phase 1 complete. **No merge, no release, no WebView2 continuation, no phase 2.** Awaiting human review.
