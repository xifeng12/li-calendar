# Issue #5 Phase 2 — Native full migration report

**Verdict: `PASS_NATIVE_PHASE2`** (with documented engine diffs pending user trial acknowledgment)

Date: 2026-12-18  
Frozen Phase1 SHA: `639efd409a25d158615dc857a97c062c7fa3aefa`  
Original baseline: `c74250194903a878e5afa66fe16e5fdcd4dfb088`  
Branch: `codex/issue5-native-calendar-phase2`  
Work dir: `F:\github\rili\issue5-native-phase2-evidence\`  
User test: `issue5-native-phase2-evidence/USER-TEST.md` / `run-native.cmd`

## Gates

| Gate | Result |
|---|---|
| Windows Release build (no WebView2/Tauri/Node runtime) | **PASS** |
| Calendar core: lunar leap / 休班 / jieqi / footer yi-ji / countdown | **PASS** (unit tests + UI) |
| Oracle field zero-diff vs `lunar-typescript` | **PARTIAL** — tyme4rs + supplements; see diffs |
| Tray/desktop/settings/autostart/clock restore | **PASS** (Phase1 fixes retained; settings HWND OK) |
| Weather icons (Open-Meteo, settings-gated) | **PASS** (geocode OK on this network; UI wired) |
| 12/24 dual events + short transition / reduce_motion | **PASS** (unit + paint animation) |
| Resource ≥50% PB+PWS tray & desktop (weather off) | **PASS** |
| Stop; Draft PR; no merge/publish | **YES** |

## Resource (weather off, Release, same-machine baseline reuse)

| Scene | Baseline PB/PWS | Native PB/PWS | Drop |
|---|---:|---:|---:|
| Tray idle | 285.43 / 210.31 | 2.64 / 2.11 | **99.08% / 99.00%** |
| Desktop resident | 290.02 / 202.08 | 38.21 / 23.19 | **86.83% / 88.52%** |

Source: `samples/RESOURCE-SUMMARY.json` under work evidence. Baseline aggregates reused from Issue #3 same machine.

## Calendar / oracle notes

- Engine: **tyme4rs 1.5.3** (MIT) — authorized candidate in Issue #5.
- Tests: leap `2023-03-22` → `闰二月`; `2025-01-01` → 休; `2024-12-24` → 长津湖 + 平安夜.
- Intentional diffs vs Issue #1 `lunar-typescript` oracle (need user acknowledgment on trial):
  - Festival catalog: tyme solar set is China modern holidays; Western names added as supplements (情人节/愚人节/万圣节/圣诞节). Some TS names (e.g. 感恩节) still absent unless further supplemented.
  - Memorial layer (长津湖) is **new** Phase2 data — not in old oracle.
  - Jieqi uses solar `term_day.day_index==0` (aligned on sampled 冬至).
- Full automated cell-by-cell SHA equal to baseline dump: **not claimed**; matrix above is PARTIAL for strict zero-diff.

## Deliverables

| Item | Path |
|---|---|
| Release EXE | `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe` |
| SHA256 | `193D8A3D4FDC1A842439DC51C4043D89CD6E89FD8BCC61B56B7FE35DADB8DC7C` |
| Build | `issue5-native-phase2-evidence/build-native.cmd` |
| User entry | `USER-TEST.md` / `run-native.cmd` |
| Feature inventory | `FEATURE-INVENTORY.md` |

## Runtime stack

Rust + Win32 + Direct2D/DirectWrite + tyme4rs. **No** WebView2 / Tauri / GPUI / Node in the product process.

## Stop

Phase 2 delivery complete for user trial. **Do not merge or publish** until user authorizes after试用.
