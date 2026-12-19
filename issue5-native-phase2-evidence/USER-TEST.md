# Windows 试用记录 · Issue #5

2026 年 12 月 19 日，用户反馈“试用没问题”，同意继续用这份程序验收资源与生命周期。[PR #6](https://github.com/xifeng12/li-calendar/pull/6) 保持草稿，未合并、未发布。

| 项目 | 值 |
|---|---|
| 启动 | `F:\github\rili\issue5-native-phase2-evidence\run-native.cmd` |
| 程序 | `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe` |
| SHA256 | `320A71FDBEE469CA857C3B21A281EFA73EBBEDFD4A9191BB18884AC4880D70B6` |
| 记录 | [校验值](EXE-SHA256.txt) · [验收报告](PHASE2-REPORT.md) · [资源数据](RESOURCE-SUMMARY.json) |

## 复现试用操作

1. 启动本地程序，点击任务栏时间或日期打开月历，再次点击收起。若已运行其他版本，先从托盘退出，避免单实例机制唤起旧窗口。
2. 在齿轮设置中启用天气，按省、市选择区县或搜索地名，确认位置并保存。可用滚轮或拖动滚动条查看设置。预报最多覆盖从当天起的 16 天，历史日期不会补天气。
3. 查看 [12 月 24 日双事件](release-check/True-20261224.png)、[元旦休标](release-check/True-20270101.png) 和 [天气关闭](release-check/False-20261224.png)。实际温度与图形取决于地点和预报。
4. 点击图钉与齿轮之间的 [通知铃铛](release-check/notifications.png)，月历收起并打开系统通知中心。Win + N 仍可使用。系统任务栏铃铛的显示偏好保持原样。

用户试用使用 `%APPDATA%\li-calendar-native\config.json`，资源验收使用隔离配置。需要回退时，从托盘正常退出原生版，再启动原版，避免两个程序同时接管时钟。
