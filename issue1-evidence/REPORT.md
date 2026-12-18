# Issue #1 Phase 1 执行回执

## 基线

| 项 | 值 |
|---|---|
| 基线 commit | `c74250194903a878e5afa66fe16e5fdcd4dfb088`（`master`） |
| 候选分支 | `codex/issue1-resource-optimization` |
| 工作环境 | WSL2 Linux（Ubuntu），非 Windows 11 真机 |
| Node | v24.22.2 |
| pnpm | 10.28.2 |
| rustc/cargo | 见本机 rustup（`x86_64-unknown-linux-gnu`） |
| Fast Anything | 3.0.0 |
| Rust Anything | 1.5.1 |
| Windows / WebView2 版本 | **未采集**（见 `BLOCKED_WINDOWS_VALIDATION`） |

## 改动摘要

1. **WebView2 隐藏态内存策略（Windows）**  
   - 文件：`src-tauri/src/window_manager/windows/webview2_memory.rs` + `taskbar_popup.rs`  
   - 行为：`hide` 后 `SetIsVisible(false)` + `MemoryUsageTargetLevel::Low`；约 30s 仍隐藏则 `NORMAL` 后 `TrySuspend`；显示前 `Resume` + `NORMAL` + 可见。代次计数取消竞态。  
   - 依赖：`webview2-com 0.38.2`、`windows-core 0.61.2`（与 wry 对齐）。

2. **按窗口动态导入 + Vite 分包**  
   - `src/main.tsx`：`lazy()` 加载各窗口；日历路径不静态导入设置页。  
   - `vite.config.ts`：`antd` / `settings` / `calendar-ui` 分包。  
   - 构建产物：入口 `index-*.js` ≈ 4.2 KB；`settings` ≈ 22.8 KB；`antd` ≈ 786 KB（仅设置/含 Tooltip 路径）；`calendar-ui` ≈ 370 KB。

3. **月历计算缓存与去重**  
   - `calendarCellModel.ts`：基础模型按 `YYYY-MM` 缓存；选中/今天叠加；单日单次 Solar/Lunar。  
   - `calendarFestivals.ts`：节日+节气共用一次转换。  
   - `useHolidayCountdown.ts`：按本地日缓存。

4. **后台轮询降频**  
   - `useCalendarViewModel.ts`：可见时 1s；`document.hidden` 时 60s；`visibilitychange` / `pageshow` / `focus` 立即 tick。

## Fast Anything 回执

- 命令：`fast-anything scan --json --quick -- node scripts/bench/calendar-workload.mjs`  
- Session：`mxswuvi9-cf1a325a9c`（完整 JSON：`issue1-evidence/fast-anything/scan-quick.json`）  
- 结论：`lunar-typescript` 为 workload 主热点；建议减少跨库调用 / 缓存——已在同语言实现。

## 确定性 workload 对比（Node，非 WebView2 内存）

### 选中态 churn（更能反映 UI 交互）

| 模式 | 重复 | avgMs 均值 | RSS MB 均值 | 相对 |
|---|---|---|---|---|
| uncached（每轮重算农历+倒计时） | 5×300 | ≈ 2.231 | ≈ 71.6 | 基线 |
| cached（月缓存+选中叠加） | 5×300 | ≈ 0.040 | ≈ 61.0 | **≈ 98% 时间下降 / ≈ 56×** |

原始：`issue1-evidence/bench/selection-*-repeats.jsonl`  
输出：倒计时均为「元旦节 / 14 天 / 2025年1月1日」；checksum 长度一致。

### 整月生成 baseline vs optimized（含重复 Solar 去除）

| 模式 | 5×300 avgMs 均值 |
|---|---|
| baseline | ≈ 7.25 |
| optimized | ≈ 6.72 |
| 约 | **~7%** |

checksum 前缀一致（行为未漂）。

## Rust Anything 回执

- 见 `issue1-evidence/rust-anything/`  
- **决策：不迁移**（`migration-decision.md`）。同语言缓存已消除交互路径瓶颈；农历规则迁 Rust 成本高且非本轮 WebView 内存主因。

## 验收对照

| 项 | 状态 |
|---|---|
| `pnpm typecheck` / `pnpm build` | 通过 |
| Biome（改动文件） | 已 `--write` 修复 |
| Linux `cargo check` | 失败于既有 macOS command 签名问题（与本轮无关）；**Windows 目标未交叉编译** |
| 静默/桌面常驻进程树私有内存 ≥20% | **`BLOCKED_WINDOWS_VALIDATION`** |
| CPU 空闲 / 冷启动 / 弹窗时延 | **`BLOCKED_WINDOWS_VALIDATION`** |
| 打开关闭弹窗×20 / 功能回归 GUI | **`BLOCKED_WINDOWS_VALIDATION`** |

## `BLOCKED_WINDOWS_VALIDATION`

当前执行环境为 WSL2 Linux，无法构建/运行 Windows WebView2 release，也无法采样 `liCalendar.exe` + 相关 WebView2 进程树。

### 建议真机复现步骤

1. 在 Windows 11 检出本 PR 分支，安装与基线相同的 WebView2 Runtime。  
2. `pnpm install && pnpm tauri build`（release）。  
3. 基线：`master @ c742501` 同机同配置再测一轮。  
4. 场景：仅托盘；桌面常驻；首次弹窗；隐藏后 30s / 5min；开闭弹窗与设置×20。  
5. 采样：进程树 Private Working Set / Private Bytes（`liCalendar.exe` + 归属 WebView2），冷启动与弹窗可交互时延。  
6. 预期：隐藏弹窗 ≥30s 后 renderer Working Set 应因 TrySuspend 明显下降（参考 WebView2 最佳实践；具体百分比以真机为准，**不得伪造达标**）。

本地入口：`scripts/bench/calendar-workload.mjs`、`scripts/bench/calendar-selection-churn.mjs`。
EOF
---

## 验收跟进（续作）

见 `issue1-evidence/ACCEPTANCE-FOLLOWUP.md`。关键修复：隐藏路径接入 `hide_calendar`、主线程窗口 clone、生产 oracle 与按窗口 chunk 证据。Windows 真机仍阻断。
