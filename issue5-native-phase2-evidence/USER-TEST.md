# Issue #5 用户试用入口（P0 修复构建）

先核对本机 EXE SHA256 与 `EXE-SHA256.txt` / `PHASE2-REPORT.md` 一致，再试用。

## 运行

```bat
F:\github\rili\issue5-native-phase2-evidence\run-native.cmd
```

或直接运行：

`F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe`

## 本轮请优先确认的 P0

1. **布局**：打开月历后，「今天」与「YYYY年M月」不重叠；一～日 7 列、6 行日期、底部宜忌/倒计时完整可见，无右侧/底部裁切。
2. **单实例**：再次双击 EXE，任务管理器中仍只有一个 `li-calendar-native`。
3. **任务栏接管**：设置中打开「任务栏增强」后，真实点击系统时钟应开关**同一个**原生日历，不应再弹出系统日历；退出后系统时钟/日历恢复。
4. 托盘左键同样开关这一个弹窗。

## 其余建议

- 翻月、选日、今天；12 月 24 日双事件与短过渡；设置中的天气/置顶/格式。
- 托盘「退出」后无残留进程。

配置：`%APPDATA%\li-calendar-native\config.json`
