# P0 / review remediation evidence (UI + ops)

SHA256: `39F06532079324648FC462053F2E673A1780FA68122F5BC6CEB4786CA561360A`  
Machine: Win10 Pro 24H2, 2560×1600 @ 150% DPI

## UI

| File | What |
|---|---|
| `screens/popup-original-like.png` | PrintWindow of native popup after UI restore |
| `screens/side-by-side-original-vs-candidate.png` | README `windows-light.png` vs candidate |
| `screens/fullscreen-popup-open.png` | Full desktop including taskbar |

## Single instance

| File | What |
|---|---|
| `ops/01-second-launch-fullscreen.png` | Second EXE launch; process count stayed 1; same popup stayed visible |

Activate path: `HostCommand::ActivatePopup` — no host `ShowWindow`, no toggle-close.

## Taskbar / tray / restore

| File | What |
|---|---|
| `ops/04-clock-click-open-fullscreen.png` | Real clock click → native popup |
| `ops/05-clock-click-close-fullscreen.png` | Second clock click → closed |
| `ops/12-tray-open-fullscreen.png` | Tray left-click → native popup |
| `ops/08-system-calendar-after-disable-fullscreen.png` | After disable → system calendar |
| `ops/14-system-calendar-after-exit-fullscreen.png` | After exit → system calendar |
| `ops/formats-*.json` | Five International keys before / during / after |

## Oracle

`oracle-compare-out.txt` — 6/6 PASS, cell_diffs=0
