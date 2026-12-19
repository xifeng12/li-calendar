# Issue #5 Phase 2 — Native full migration report (P0 trial fix)

**Verdict: `FAIL_NATIVE_PHASE2` until user re-trial confirms P0.**  
Local P0 remediations are in this build; do not merge or publish.

Date: 2026-12-19  
Frozen Phase1 SHA: `639efd409a25d158615dc857a97c062c7fa3aefa`  
Original baseline: `c74250194903a878e5afa66fe16e5fdcd4dfb088`  
Branch: `codex/issue5-native-calendar-phase2`  
Draft PR: https://github.com/xifeng12/li-calendar/pull/6  
Work dir: `F:\github\rili\issue5-native-phase2-evidence\`  
User test: `issue5-native-phase2-evidence/USER-TEST.md`

## Environment of this P0 pass

| Item | Value |
|---|---|
| OS | Windows 10 Pro 24H2, build 26100.6899 |
| Scale | 150% (`GetDpiForWindow=144`) |
| Physical screen | 2560×1600 |
| Release EXE | `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe` |
| SHA256 | `0680220301A894B651DE5B6838BB2BB0D89A26916E0DAEB06938851689384DD3` |

## User-trial P0 (2026-12-18)

User screenshots showed title overlap, clipped weekday/date columns, second EXE instance, and worse layout after taskbar takeover.

| P0 | Local result | Evidence |
|---|---|---|
| Layout / DPI clip + title overlap | Fixed on this machine | `screens/popup-p0-layout.png` — 7×6 grid, 今天/月份/翻月, footer 宜忌/倒计时 |
| Single instance | Second launch exits; process count stays 1 | mutex `Local\li-calendar-native-single-instance` |
| Taskbar clock takeover | Real mouse click at clock center opens/closes native popup; no system calendar flyout observed | `screens/popup-clock-takeover.png`, lifecycle `taskbar_clock_enabled` → click show/hide → `taskbar_restored_and_exit` |

Root cause of clip: Per-Monitor V2 physical `GetClientRect` pixels were used as D2D DIPs while the HWND target DPI did not match; 「今天」 and month title shared the same left origin. Window size now uses `AdjustWindowRectEx` client DIPs scaled by DPI; paint/hit-test use D2D `GetSize()` DIPs; popup is clamped to the monitor work area.

## Previously accepted (not re-optimized)

- Month-nav mutex deadlock fix
- Oracle 6-scenario cell checksum 0 diff; this pass also compares `festivals` / `festivalsWithJieQi` / `countdown`
- Weather D2D icons + async cache
- Finite 240ms dual-event fade
- Resource ≥50% PB/PWS (prior 3-round matrix; not re-sampled this P0 pass)

## Remaining for user re-trial

Please re-run the new EXE (check SHA256) and confirm:

1. Direct launch / tray: full calendar, no clip, no title overlap
2. Double-click EXE twice: only one process
3. Enable 任务栏增强, click system clock: native calendar toggles, system flyout does not appear
4. Exit restores clock formats

## Stop

P0 fix build delivered for user re-trial. **Do not merge Draft PR #6 or publish.**
