# Issue #3 Phase 1 — Native PoC Report (2nd review revalidation)

**Verdict: `PASS_NATIVE_POC`** (after 2nd-review blockers fixed + revalidated)

Date: 2026-12-18  
Baseline SHA: `c74250194903a878e5afa66fe16e5fdcd4dfb088`  
PoC branch: `codex/issue3-native-rust-poc`  
Draft PR: #4  
Work dir: `F:\github\rili\issue3-native-poc-evidence\`

## 2nd-review blockers → fixes

| Blocker | Fix |
|---|---|
| Tray startup double-lock when `desktop_enabled=false` | Read `want_desktop`/`want_taskbar` under a short lock, then init after release |
| GUI 14/14 over-claimed PostMessage-only paths | Rewrote `gui-validate.ps1`: tray Shell callback + clock physical click + popup chrome clicks + desktop drag/Win+D + 20x HWND checks; split `checks` vs `commandRegression`; preserve/restore real user registry in finally |
| Hook fail still Ok; clock write without successful read | `hook::start` returns Err on timeout/fail; `enable` rolls back clock; `apply_custom_clock_text` refuses write if snapshot read fails; restore returns Err on write failure |
| DPI mismatch broke clock hit testing | Per-monitor DPI awareness at process start; clock rect dump for validation |

## Resource (post-fix remeasure)

| Scene | Baseline PB/PWS | Native PB/PWS | Drop |
|---|---:|---:|---:|
| Tray idle | 285.43 / 210.31 | 1.67 / 1.19 | ~99.4% / ~99.4% |
| Desktop painted | 290.02 / 202.08 | 37.15 / 22.24 | ~87.2% / ~89.0% |

Baseline samples reused. Native tray+desktop remeasured on fixed binary after startup-fix. Tray path exercised with desktop=false (former deadlock config) and message-loop proven via tray open/close before acceptance.

## GUI validation

`scripts/gui-validate.ps1` → **ui 18/18 PASS**, commandRegression 2/2 PASS.

Includes: cold start desktop-off, tray icon rect, WM_TRAYICON open (~31ms), month/day clicks, 20x visible open/close (~17ms avg), physical clock click via app `clock_rect.json`, desktop visible+drag+Win+D, registry 5-key modify/restore, GUI exit, tray-idle message loop alive, idle CPU Δ=0, user registry finally restored.

## Build

```bat
issue3-native-poc-evidence\build-native.cmd
```

Artifact SHA256: `5C0F5EDA5F772FF0E9C8CE69525BDDEEF68CE41DC4EE364A388B39E05DF18BF1`

## Stop

Phase 1 complete. **No merge, no release, no phase 2.** Awaiting human review on Draft PR #4.
