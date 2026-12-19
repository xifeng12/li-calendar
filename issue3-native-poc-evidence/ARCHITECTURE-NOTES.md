# Reference notes (architecture only — no AGPL source copied)

## Argus cb23ea3087b80a3883da607ca2cd9ab21f02e5e8
- Host: independent message loop, Shell_NotifyIcon tray, on-demand popup create/destroy
- Taskbar HWND component + anchor geometry
- Desktop window lifecycle / exit cleanup
- OMIT: task manager takeover, privileged service, drivers

## Arke 9b32d3f2f003e0d6b50d49cf118b2f1f237bfdfc
- Popup DPI / focus / restore patterns
- System change undo on exit
- OMIT: folder handler, search service, etc.

## License
Both AGPL-3.0 — borrow architecture ideas only; implement original code under li-calendar repo license.
GPUI evaluated: Apache-2.0, Windows supported (gpui 0.3). Phase-1 PoC uses Win32+Direct2D for popup+desktop to keep single graphics stack and zero GPU context in tray-idle; documented in PHASE1-REPORT.
