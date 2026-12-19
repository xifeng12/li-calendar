# Issue #5 UX-reject 复测入口

先核对本机 EXE SHA256 与 `EXE-SHA256.txt` / `PHASE2-REPORT.md` 一致。

## 运行

```bat
F:\github\rili\issue5-native-phase2-evidence\run-native.cmd
```

EXE: `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe`  
SHA256: `B79C65423C8A6266C0D61F49F377DFF6F7095A776803A7384AFCF342C0518F9C`

## 请重点确认（针对驳回项）

1. **页脚**：选中 12/24 后，「平安夜」与「长津湖…」各占一行、带不同图标；宜/忌按整词换行，不挤成一团。
2. **双事件**：格子短标题 + 蓝菱形/红纪念标；动效开时切换可见过渡（帧证据见 `final/dual-1224-anim-f*.png`）；「减少动效」关闭过渡。
3. **天气**：设置开天气并解析城市后，月格天气图标应可辨认（非小点）；页脚有气温。

其它抽查：原版级界面、单实例、任务栏接管、退出无残留。

配置：`%APPDATA%\li-calendar-native\config.json`
