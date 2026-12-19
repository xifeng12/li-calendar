# Issue #5 P0 试用阻断修复证据

Date: 2026-12-19
Windows: 10 Pro 24H2 build 26100.6899
Scale: 150% (GetDpiForWindow=144)
Screen: 2560x1600 physical
EXE: `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe`
SHA256: `0680220301A894B651DE5B6838BB2BB0D89A26916E0DAEB06938851689384DD3`

## P0-1 任务栏时钟接管
- 配置 `taskbar_enabled=true`，lifecycle: `taskbar_clock_enabled`
- 时钟矩形: left=2425 top=1528 right=2542 bottom=1600
- 真实鼠标点击时钟中心 (2483,1564)
- 第一次点击: 原生日历出现；第二次点击: 收起
- 可见窗口扫描未见系统日历飞出
- 退出: `taskbar_restored_and_exit`，无残留进程
- 截图: `screens/popup-clock-takeover.png`

## P0-2 布局 / DPI
- 根因: Per-Monitor V2 下 GetClientRect 物理像素与 D2D DIP 混用；标题与「今天」同坐标
- 修复后客户区 780x960 @ 144 DPI；完整 7 列 × 6 行、今天/月份/翻月、底部宜忌倒计时均可见
- 截图: `screens/popup-p0-layout.png` 及 crop-header/weekdays/footer

## P0-3 单实例
- 第二次启动 `p2_exited=True`，进程数保持 1

## Oracle
- festivals / festivalsWithJieQi / countdown 已纳入 `oracle_compare`
- 6/6 PASS, cell_diffs=0
