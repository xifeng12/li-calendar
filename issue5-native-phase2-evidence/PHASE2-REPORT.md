# Issue #5 Phase 2 — UX-reject retest build

**Verdict: UX-reject fixes ready for user retest — not declaring PASS; do not merge or publish.**  
Addresses review **7858188946** (footer overcrowding, dual-event join-string/identical frames, weather-as-dots).

Date: 2026-12-19  
Branch: `codex/issue5-native-calendar-phase2`  
Draft PR: https://github.com/xifeng12/li-calendar/pull/6  
Work dir: `F:\github\rili\issue5-native-phase2-evidence\` (synced from repo `li-calendar/issue5-native-phase2-evidence/`)

## Build

| Item | Value |
|---|---|
| OS | Windows 10 Pro 24H2, 2560×1600 @ **150% DPI** |
| Release EXE | `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe` |
| SHA256 | `B79C65423C8A6266C0D61F49F377DFF6F7095A776803A7384AFCF342C0518F9C` |

## Fixes vs prior close-out (`AB893932…`)

1. **Footer**: festival/memorial/jieqi each on its own row with distinct kind icons (no ` · ` join-string); 宜/忌 whole-term wrap with hanging indent under text; popup logical height 680 / footer band 200 DIP.
2. **Dual-event**: cell shows ≤2-glyph caption + blue diamond (festival) / red ribbon (memorial) marks; 360ms crossfade; anim capture frames have **4/4 unique SHA256** (`final/UX-RETEST-HASHES.json`).
3. **Weather**: cell glyphs drawn at **18 DIP** with sun rays / multi-lobe clouds / rain streaks (not 8 DIP dots); footer still shows real `气温 max° / min°`.

## Evidence (retest)

| Path | What |
|---|---|
| `final/dual-1224-settled.png` | Dec 24; separate footer rows; dual marks |
| `final/dual-1224-anim-f0.png` … `f2.png` | Mid-transition frames (distinct hashes) |
| `final/dual-1224-anim-on.png` | End of motion path |
| `final/dual-1224-reduce-motion.png` | reduce_motion on |
| `final/weather-on-1224.png` | Weather on (北京); larger icons + footer temps |
| `final/UX-RETEST-HASHES.json` | Frame hashes + `anim_unique=4/4` |
| `final/crop-footer-dual.png` | Footer crop |
| `final/crop-weather-week.png` | Weather week crop |
| `scripts/capture-ux-fix.ps1` | Repro capture |

P0 ops evidence under `ops/` unchanged (accepted earlier).

## Oracle / tests

- `cargo test --lib`: 8/8 ok  
- `oracle_compare`: 6/6 zero-diff  

## Resource

UI-first retest EXE; prior ≥50% PB/PWS matrix still applies to architecture. Full remeasure deferred unless user requests (display fixes only).

## Stop

Ready for user confirmation of the three UX items. **Do not merge Draft PR #6 or publish.**
