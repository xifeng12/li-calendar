# Issue #3 Phase 1 — Native PoC Report (review revalidation)

**Verdict: `PASS_NATIVE_POC`** (after review blockers fixed + revalidated)

Date: 2026-12-18  
Machine: Windows 11 Pro 10.0.26100 / i7-13620H / 31.7 GB / WebView2 present but **unused by PoC**  
Baseline SHA: `c74250194903a878e5afa66fe16e5fdcd4dfb088`  
PoC branch: `codex/issue3-native-rust-poc`  
Work dir: `F:\github\rili\issue3-native-poc-evidence\`  
Draft PR: #4

## Review blockers → fixes

| Blocker | Fix |
|---|---|
| `SharedState` held across CreateWindow/UpdateWindow (paint reentrancy deadlock) | `ensure_popup` / `show_desktop` / hide / exit no longer hold the mutex across create/show/destroy; paint path only clones month under a short lock; `InvalidateRect` only while holding lock (no `UpdateWindow`) |
| Clock registry save/restore incomplete | Save/restore all five keys (`sShortTime`, `sTimeFormat`, `sLongTime`, `sShortDate`, `sLongDate`) with per-key `Option` (missing → delete on restore) |
| Hook thread not quit/joined; enable async | Hook thread publishes tid + ready flag; `stop` posts `WM_QUIT`, joins; `start` waits for ready (≤3s) |

## Verdict gates

| Gate | Result |
|---|---|
| Tray idle Private Bytes ≥50% drop vs same-machine baseline | **PASS** (~99.4%) |
| Tray idle Private Working Set ≥50% drop | **PASS** (~99.4%) |
| Desktop resident Private Bytes ≥50% drop | **PASS** (~87.2%) |
| Desktop resident Private Working Set ≥50% drop | **PASS** (~89.0%) |
| No WebView2/Tauri/Node at runtime | **PASS** (single process) |
| Windows release build | **PASS** |
| Real tray / taskbar / popup / desktop interactive | **PASS** (GUI validate 14/14) |
| Stop after phase 1; no merge/publish | **YES** |

## Resource table (authoritative, post-fix remeasure)

Private Bytes via `GetProcessMemoryInfo` PrivateUsage; Private WS via WMI `WorkingSetPrivate`.  
Baseline 3-run samples reused (config unchanged). Native tray/desktop remeasured on fixed binary.

### Tray idle (desktop off) — 3 runs

| Run | Baseline PB / PWS | Native PB / PWS |
|---:|---:|---:|
| 1 | 289.92 / 214.79 | 1.68 / 1.20 |
| 2 | 287.16 / 212.85 | 1.67 / 1.18 |
| 3 | 279.22 / 203.29 | 1.66 / 1.18 |
| **Mean** | **285.43 / 210.31** | **1.67 / 1.19** |
| **Drop** | | **-99.41% / -99.44%** |

### Desktop resident (painted D2D via normal show path) — 3 runs

| Run | Native PB / PWS |
|---:|---:|
| 1 | 37.14 / 22.24 |
| 2 | 37.14 / 22.22 |
| 3 | 37.10 / 22.18 |
| **Mean** | **37.13 / 22.21** |

Baseline desktop mean: PB **290.02** / PWS **202.08** MB  
**Drop: PB -87.20% / PWS -89.01%** (both ≥50%).

### SUMMARY.json hygiene

- Aggregate desktop numbers use **painted** samples only.
- First-pass BOM desktop samples (~1.7 MB, desktop never shown) kept as `native_desktop_resident_bom_discarded` with `authoritative: false`.
- Prior `CORRECTED-DESKTOP.json` (~32.9/18.0) came from external `InvalidateRect` force-paint; **`logDesktop=0`** meant lifecycle log never saw `desktop_shown` because that path bypassed `show_desktop`. This remeasure uses config-driven show → ~37/22 MB and normal lifecycle.

### Popup lifecycle (supplemental)

| Scenario | Notes |
|---|---|
| First open | GUI open ~432 ms; visible HWND |
| Hidden 30s | PB/PWS 1.59 / 1.15 MB after destroy-on-hide |
| Hot open | ~305 ms settle; 1.59 / 1.15 MB |
| Hidden 5min | 1.68 / 1.21 MB |
| 20× open/close | avg open post latency ~128 ms; no leftover HWND |

Idle CPU Δ over 5s: **0**. Cold start to host HWND: **~150 ms**.

## GUI validation

Script: `issue3-native-poc-evidence/scripts/gui-validate.ps1`  
Result: **14/14 PASS** (local `samples/gui-validate/GUI-VALIDATE.json`)

Covered: cold start, desktop HWND visible, all 5 clock keys modified then restored on disable and on GUI exit, popup show/hide/destroy, month prev/next without deadlock, 20× open/close, hook enable/disable ×3 without hang, clean GUI exit, no leftover process.

## Architecture (unchanged direction)

- Win32 tray host + Direct2D/DirectWrite popup/desktop; no WebView2/Tauri/Node.
- Argus/Arke architecture notes only (no AGPL source copied).
- GPUI evaluated; not introduced this phase.

## Build / reproduce

```bat
issue3-native-poc-evidence\build-native.cmd
set ISSUE3_EVIDENCE_ROOT=F:\github\rili\issue3-native-poc-evidence
powershell -File issue3-native-poc-evidence\scripts\gui-validate.ps1
powershell -File issue3-native-poc-evidence\scripts\measure-phase1.ps1
```

Artifact SHA256: `48D9E8B086C1F21721A8C2776AC9E0B6DCD4A5FBA4AA48ADC1A16399BD283ACA`

Repo scripts: `build-native.cmd`, `scripts/sample-tree.ps1`, `scripts/write-native-config.ps1` (UTF-8 **no BOM**), `scripts/measure-phase1.ps1`, `scripts/gui-validate.ps1`.  
Raw JSONL remains under local `F:\github\rili\issue3-native-poc-evidence\samples\` (not bulk-uploaded).

## Implemented vs deferred

**Implemented:** tray, taskbar clock + hook lifecycle, D2D popup (destroy-on-hide), D2D desktop, config, exit cleanup, review blocker fixes, GUI + resource revalidation.  
**Deferred (phase 2):** full lunar/oracle, 宜忌/调休, settings UI, themes, autostart, installer, macOS/mobile.

## Stop

Phase 1 complete after review revalidation. **No merge, no release, no phase 2, no WebView2 continuation.** Awaiting human review on Draft PR #4.
