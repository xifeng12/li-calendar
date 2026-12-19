# Issue #5 最终收口试用入口

先核对本机 EXE SHA256 与 `EXE-SHA256.txt` / `PHASE2-REPORT.md` 一致。

## 运行

```bat
F:\github\rili\issue5-native-phase2-evidence\run-native.cmd
```

EXE: `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe`  
SHA256: `AB89393215447368FED5A7D1FB2BE1686CE374A9BD39CF41C7B5C9096759FC20`

## 请确认

1. 原版级界面（日期/星期、工具栏、今/▲/▼、圆形今天、休班、页脚）
2. 选中 **12月24日**：页脚同时可见「平安夜」与「长津湖…」；格子有多事件点；动效开/关（设置「减少动效」）
3. 设置：天气开 +「解析坐标」定位城市后保存；月格天气图标；页脚气温
4. 单实例 / 任务栏接管 / 退出恢复（P0 已自验，可抽查）
5. 桌面日历开关、退出无残留进程

配置：`%APPDATA%\li-calendar-native\config.json`
