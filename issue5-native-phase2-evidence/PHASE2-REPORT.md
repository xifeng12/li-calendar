# Issue #5 Phase 2 — Native full migration report (UI/ops remediation)

**Verdict: remediations self-verified at 150% DPI; awaiting review — do not merge or publish.**  
Previous FAIL items (product UI baseline, fullscreen taskbar evidence, single-instance activate) addressed in this build.

Date: 2026-12-19  
Frozen Phase1 SHA: `639efd409a25d158615dc857a97c062c7fa3aefa`  
Original baseline: `c74250194903a878e5afa66fe16e5fdcd4dfb088`  
Branch: `codex/issue5-native-calendar-phase2`  
Draft PR: https://github.com/xifeng12/li-calendar/pull/6  
Work dir: `F:\github\rili\issue5-native-phase2-evidence\`  
User test: `issue5-native-phase2-evidence/USER-TEST.md`

## Environment

| Item | Value |
|---|---|
| OS | Windows 10 Pro 24H2, build 26100.6899 |
| Scale | 150% (`GetDpiForMonitor=144`) |
| Physical screen | 2560×1600 |
| Release EXE | `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe` |
| SHA256 | `39F06532079324648FC462053F2E673A1780FA68122F5BC6CEB4786CA561360A` |

## This round: review blockers fixed

### 1. Product UI closer to original Windows baseline

D2D chrome now matches original hierarchy:

- Header: `YYYY年M月D日 星期X` + lunar subtitle
- Toolbar: theme / pin / settings / collapse
- Month nav: title + `今` / ▲ / ▼
- Compact centered circular cells; today fill; selected ring; hover; 休/班 badges
- Sectioned footer: festivals · 宜/忌 badges · countdown

Evidence:

- `screens/popup-original-like.png` (PrintWindow client)
- `screens/popup-original-like-screen.png` (screen crop)
- `screens/side-by-side-original-vs-candidate.png` (README original vs candidate)
- `screens/fullscreen-popup-open.png` (full desktop + taskbar)

### 2. Single-instance activate path

Second launch no longer `ShowWindow`s the hidden host or `TogglePopup`-closes a visible popup. It posts `ActivatePopup` (show/foreground only).

Recorded:

| Check | Result |
|---|---|
| Process after second EXE | still 1 (`Id` unchanged) |
| Host visible | false |
| Popup | same HWND, still visible |
| Tray tip count (UIA name) | 1 |

Evidence: `ops/01-second-launch-fullscreen.png`

### 3. Fullscreen taskbar takeover + format restore

Real mouse clicks at clock center (`clock_rect.json` 2425,1528–2542,1600):

| Step | Result | Evidence |
|---|---|---|
| Clock click open | native popup visible; taskbar in frame | `ops/04-clock-click-open-fullscreen.png` |
| Clock click close | popup gone; no system flyout | `ops/05-clock-click-close-fullscreen.png` |
| Tray left-click open | popup visible; tray count 1 | `ops/12-tray-open-fullscreen.png` |
| Disable taskbar → clock click | system calendar flyout returns | `ops/08-system-calendar-after-disable-fullscreen.png` |
| Exit → clock click | system calendar flyout returns | `ops/14-system-calendar-after-exit-fullscreen.png` |

International format five-value record (`custom_tray_clock=true` probe):

| Stage | sShortTime | sTimeFormat | sLongTime | sShortDate | sLongDate |
|---|---|---|---|---|---|
| Before | `HH:mm` | `HH:mm:ss` | `HH:mm:ss` | `yyyy/M/d` | `yyyy年M月d日` |
| During takeover | `'NATIVE' HH:mm` | `'NATIVE' HH:mm` | `'NATIVE' HH:mm` | `yyyy-MM-dd` | `yyyy-MM-dd` |
| After disable | restored | restored | restored | restored | restored |
| After exit | restored | restored | restored | restored | restored |

JSON: `ops/formats-before.json`, `ops/formats-during.json`, `ops/formats-after-disable.json`, `ops/formats-after-exit.json`

## Previously accepted (not re-opened)

- Month-nav mutex deadlock fix
- Oracle 6/6 cell checksum 0 diff + festivals / festivalsWithJieQi / countdown — this EXE re-run: `oracle-compare-out.txt`
- Weather D2D icons + async cache (feature retained; config weather off in this ops pass)
- Finite 240ms dual-event fade
- Resource ≥50% PB/PWS prior 3-round matrix (not re-sampled)

## Self-verify notes

- Priority scale 150% completed on this machine.
- 100%/125% not reconfigured on this host (single 150% monitor); layout uses Per-Monitor V2 DIPs.
- Config reset after format probe: `custom_tray_clock=false`, `taskbar_enabled=false`.

## Stop

Remediation EXE + evidence delivered for review. **Do not merge Draft PR #6 or publish.**
