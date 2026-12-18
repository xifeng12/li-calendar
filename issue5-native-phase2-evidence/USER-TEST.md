# Issue #5 用户试用入口

## 运行

```bat
F:\github\rili\issue5-native-phase2-evidence\run-native.cmd
```

或直接运行：

`F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe`

SHA256 见 `PHASE2-REPORT.md`。

## 建议试用清单

1. **托盘**：左键打开/关闭月历；右键菜单（打开、桌面、任务栏时钟、设置、退出）。
2. **月历**：翻月、选日、今天；看农历/节气/休班角标；页脚节日·宜忌·倒计时。
3. **12 月 24 日**：应同时有「长津湖战役胜利纪念日」与「平安夜」；默认短过渡切换格内标题；设置里可开「减少动画」。
4. **天气**：设置中启用天气并填写城市 →「解析坐标」→ 保存；月格今天/未来有预报时显示天气字标；关闭天气后不应再请求网络。
5. **任务栏时钟**：启用后改写区域格式；禁用或退出后五项格式应还原。
6. **桌面组件**：显示、拖动、Win+D 后仍在；位置会记住。
7. **退出**：托盘「退出」后无残留进程；系统时间格式正常。

配置：`%APPDATA%\li-calendar-native\config.json`  
原版 `liConfig.json` 仅在原生配置缺失时只读导入映射，不会改写原文件。
