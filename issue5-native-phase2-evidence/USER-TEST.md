# Issue #5 用户试用入口（UI/ops 修复构建）

先核对本机 EXE SHA256 与 `EXE-SHA256.txt` / `PHASE2-REPORT.md` 一致，再试用。

## 运行

```bat
F:\github\rili\issue5-native-phase2-evidence\run-native.cmd
```

或直接运行：

`F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe`

SHA256: `39F06532079324648FC462053F2E673A1780FA68122F5BC6CEB4786CA561360A`

## 本轮请确认

1. **原版级界面**：完整日期/星期标题、农历副标题、主题/置顶/设置/收起、今/上下月、圆形今天、休班角标、分区页脚。
2. **单实例**：再次双击 EXE，进程仍为 1；已打开的月历不会被关掉；隐藏宿主不会被 ShowWindow。
3. **任务栏接管**：设置打开「任务栏增强」后，真实点击系统时钟开关原生日历；退出或关闭增强后系统日历恢复。
4. **托盘**：左键打开同一弹窗；托盘只有一个「松鼠日历 Native」。

## 其余建议

- 翻月、选日、今天；12 月 24 日双事件短过渡；设置中的天气/置顶/格式。
- 托盘「退出」后无残留进程。

配置：`%APPDATA%\li-calendar-native\config.json`
