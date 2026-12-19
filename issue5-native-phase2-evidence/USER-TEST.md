# Windows 试用记录 · Issue #5

2026 年 12 月 19 日，用户确认温度负零修复版试用没有问题，同意继续用这份程序验收资源与生命周期。[PR #6](https://github.com/xifeng12/li-calendar/pull/6) 保持草稿，未合并、未发布。

| 项目 | 值 |
|---|---|
| 启动 | `F:\github\rili\issue5-native-phase2-evidence\run-native.cmd` |
| 程序 | `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe` |
| SHA256 | `D73A621877C9099D1A5FC0127F6E5876B694D4B84E0D0D4BCDC9FC8BFA85FC7B` |
| 记录 | [校验值](EXE-SHA256.txt) · [验收报告](PHASE2-REPORT.md) · [资源数据](RESOURCE-SUMMARY.json) |

[试用版实测](release-check/zero-trial.png) 显示气温 0° / -7°。最高温和最低温取整至零时均不显示负号。

## 复现试用操作

1. 启动本地程序，点击任务栏时间或日期打开月历，再次点击收起。若已运行其他版本，先从托盘退出，避免单实例机制唤起旧窗口。
2. 在齿轮设置中启用天气，按省、市选择区县或搜索地名，确认位置并保存。可用滚轮或拖动滚动条查看设置。预报最多覆盖从当天起的 16 天，历史日期不会补天气。
3. 查看 [12 月 24 日双事件](release-check/True-20261224.png)、[元旦休标](release-check/True-20270101.png) 和 [天气关闭](release-check/False-20261224.png)。实际温度与图形取决于地点和预报。
4. 点击图钉与齿轮之间的 [通知铃铛（上版示意）](history/320A71FD/notifications.png)，月历收起并打开系统通知中心。Win + N 仍可使用。系统任务栏铃铛的显示偏好保持原样。

用户试用使用 `%APPDATA%\li-calendar-native\config.json`，资源验收使用隔离配置。需要回退时，从托盘正常退出原生版，再启动原版，避免两个程序同时接管时钟。
