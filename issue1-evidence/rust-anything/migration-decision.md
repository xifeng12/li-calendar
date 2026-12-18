# Rust Anything 迁移决策（Issue #1 Phase 1）

## 工具版本
- rust-anything 1.5.1
- 命令：`rust-anything analyze --lang ts --json`、`rust-anything profile --lang ts --json . -- node scripts/bench/calendar-selection-churn.mjs`

## 结论：**本轮不迁移农历/日期计算核心到 Rust**

### 理由（有证据）
1. Fast Anything（3.0.0）对 `scripts/bench/calendar-workload.mjs` 的 quick scan 显示热点在 `lunar-typescript`（倒计时约 62%、单元格约 24%）。
2. 同语言优化（按月缓存基础单元格 + 选中态叠加 + 倒计时按日缓存）后，选中 churn 路径从约 **2.23 ms/次 → 0.04 ms/次**（约 **56×**，5 次重复稳定），输出 checksum 长度与倒计时结果一致。
3. 常驻场景下每秒 tick 已有同日短路；隐藏窗口轮询降为 60s。农历计算不再是常驻 CPU/内存主因。
4. Issue 要求：仅当第二步之后仍存在瓶颈或能明显削减常驻依赖时才迁移；且不得为提高 Rust 占比强制迁移。WebView2 常驻内存需 Windows 真机验证，与把 lunar 搬到 Rust 无直接关系。
5. 完整农历/节气/法定假日规则迁移成本高，易行为回归；本轮保留 JS `lunar-typescript` 作为 oracle。

### 未执行项
- `bridge` / `record` / `diff` / `gate` / `bench`：因决策为不迁移，跳过。原因如上，非工具故障。
