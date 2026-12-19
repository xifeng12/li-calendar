# Issue #5 · Windows 最终试用

等待用户确认。Draft PR #6 保持草稿，未合并、未发布。

双击本机 `F:\github\rili\issue5-native-phase2-evidence\run-native.cmd`。如已运行旧版，请先从托盘退出旧实例，避免单实例机制唤起旧窗口。

| 本次交付 | 值 |
|---|---|
| Release | `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe` |
| SHA256 | `D79C7BFB8092480EE3A53A875F708066EF7FE5A501D2AF9B4E55C54E31CA34D7` |
| 核对 | [EXE-SHA256.txt](EXE-SHA256.txt) · [验收记录](PHASE2-REPORT.md) |

## 请重点看天气和日期是否容易区分

1. 在设置中开启天气，搜索并选择城市。预报加载后查看今天和选中日，晴、云图标应与数字、农历及圆环分开，详情保留气温。
2. 选中 2026 年 12 月 24 日，观察双事件标记与短标题过渡。详情仍分两行显示平安夜、长津湖战役胜利纪念日。选中跨月的元旦，查看“休”角标和标题。
3. 关闭天气，确认图标和气温消失，日期布局恢复。完成后从托盘退出。

预报只覆盖当天起最多 16 天，过期日期不会补历史天气。可对照采集当天的完整窗口查看 [19 日](release-check/True-20261219.png)、[24 日](release-check/True-20261224.png)、[元旦](release-check/True-20270101.png) 和 [天气关闭](release-check/False-20261224.png)。

试用沿用本机原生配置 `%APPDATA%\li-calendar-native\config.json`。本次自动验收另用隔离目录。若需回退，退出原生版后再启动原版，避免两个实例同时接管时钟。
