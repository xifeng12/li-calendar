# Issue #1 验收阻断项跟进（PR #2 续作）

对应验收复核中的 5 项阻断；本轮在现有 PR 分支继续处理。

## 1. Windows `run_on_main_thread` 借用

- **修复：** `webview2_memory.rs` 在 `run_on_main_thread` 前 `clone` 窗口句柄，闭包内只用克隆值。
- **编译：** 仍无 Windows 目标交叉编译产物；Linux `cargo check` 在**基线 `c742501` 与候选**上均因既有 macOS command 签名失败（已用 worktree 核实，非本轮引入）。

## 2. 真实隐藏路径漏接

- **前端：** `closeOrHideCalendarWindow('popup')` → `invoke('hide_calendar')`，失败才回退 `hide()`；`macos-popup` 仍直接 hide。
- **后端：** `hide_calendar` 改为 `require_enabled: false`（托盘弹窗在未启用任务栏替换时也能走策略）。
- **打开设置：** `open_main_window` 隐藏 calendar 时优先 `wm.hide_popup()`，不再裸 `hide()`。
- **仍 `BLOCKED_WINDOWS_VALIDATION`：** 点击收起 / 失焦 / 再唤起的 GUI 路径需真机确认 Low/TrySuspend/Resume。

## 3. 生产模块完整行为校验

- 脚本：`pnpm --silent bench:oracle` → `scripts/bench/production-oracle.mts`
- **直接 import 生产模块**（非脚本自实现），6 场景含跨月/跨年/闰月/节气休班/春节周。
- 校验：直接路径 vs 缓存路径 42 格全字段一致；月份缓存引用命中；倒计时纯函数/hook/二次缓存一致；选中叠加不污染 base。
- 结果：`issue1-evidence/bench/production-oracle.json` → **`ok: true`**。

## 4. 分包证据

- 脚本：`pnpm --silent bench:chunks`
- 按窗口排除其它 lazy loader 后展开闭包（避免入口 `lazy()` 静态扫全量误报）。
- 结果（`issue1-evidence/bench/window-chunks.json`）：
  - popup/desktop：**不加载 settings**；**仍加载 antd**（CalendarMonthGrid → Tooltip，预期保留）。
  - main：加载 settings + antd。

## 5. Windows 真机

仍为 **`BLOCKED_WINDOWS_VALIDATION`**。步骤见 `REPORT.md`。

## Fast Anything（续）

- `fast-anything scan --json -- pnpm --silent bench:oracle`
- Session：`mxsxhe0h-e35cf10dbe`
- `stdoutChecks`: census/profile **true**（稳定输出，无动态计时字段干扰）
- context 指向 `getCalendarCellBaseModel` 重复调用；生产路径已由 `getCachedMonthBaseModels` 覆盖选中 churn。未对新候选再跑 `go/verify`（缓存已在树中，oracle 已证明行为一致）。
