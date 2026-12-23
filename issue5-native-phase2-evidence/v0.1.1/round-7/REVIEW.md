# 第七轮 · 最终安装版试用回执

**试用已交付，技术验收 BLOCKED。** [原验收单](../../V0.1.1-ACCEPTANCE.md#issue7-final) · [第六轮起点](../round-6/REVIEW.md) · [候选清单](candidate.json) · [包内校验](verified.json) · [进程及启动来源](final.json) · [入口核对](entries.json) · [账户比对](checks.json)

## 冻结和交付 PASS

从干净工作区及 PR 分支 `6078da3` 开始。按第三轮清单复算旧包和 EXE，确认旧试用 PID 25168。只修改 [paint.rs](../../../native-poc/src/ui/paint.rs) 中双事件布局和相应测试。针对性测试通过后从 `dd1c1c72e90696e89736729e914e9b4eb88c4bb3` 一次打包。期间远端新增 `24f0b72` 仅整合验收文档，已保留，冻结后未变更产品。

- Windows x64 原件在工作树同级 `issue7-artifacts/candidate-dd1c1c7/LiCalendar-Native-0.1.1-windows-x64-setup.exe`。1,016,697 字节，[Setup SHA256](LiCalendar-Native-0.1.1-windows-x64-setup.exe.sha256) `67d154e99d818d21768707d73e642b5744e5ff7b5855423f0a7615c5751d28d7`。
- [EXE SHA256](li-calendar-native.exe.sha256) `c125b428810ead5fc80d389620768cfa3b64eea4045b7059acb46227fa066a06`，2,075,136 字节。按第七轮源码和清单核对同名校验文件、打包前文件、解压的 NSIS 载荷、实装文件及 PID 对应路径。
- 正常退出旧宿主后用原件 /S 原位更新。最终从开始菜单 **松鼠日历 Native** 启动，`%LOCALAPPDATA%\Programs\LiCalendarNative\li-calendar-native.exe`，PID **40336**，会话 1，所有者通过。无启动参数，个人配置，未设置测试模式。重复启动 PID 19068 退出码 0，原进程弹窗 HWND 857458，仍仅一个进程。Shell 查询该宿主图标 ID 1 成功，托盘和时钟接管就绪。
- 登记、卸载路径、菜单、实际进程和唯一 Startup 的 `LiCalendarNative.lnk` 指向同一安装目录，链接参数 `--autostart`，无额外 Run 或 RunOnce。手动启动记录不计登录通过。
- [Release 测试](tests.txt) 库 14 通过，程序 31 通过。已有遮挡交互测试按原设置忽略 1 项。未改窗口驻留、销毁、缓存、渲染资源或其他功能。

## 双事件修复

旧版把标记中心放在圆周下方 1 个逻辑像素，标记半高已达 4.5。现在两个图标按单元格下角定位，按距最近图标的距离限制圈半径，留出笔画间隙。带天气时保留圆心水平偏移，双事件格取消向下偏移。新增测试覆盖有无详情、桌面格及天气偏移。

**150% 实图 PASS**。同一安装文件，测试进程使用独立配置，关闭接管，按宿主命令选中 2026-12-24。PrintWindow 采集实际窗口，按[逐帧时间和 PID](frames.json)记录。下表为原始像素局部，点击可看整窗。旧图取自第五轮，天气和当天日期不同。

|主题|修复前|切换前|过渡中|第二项|动画结束|
|---|---|---|---|---|---|
|浅色|[![旧浅](detail-0.png)](../round-5/dpi/light-dec24-2302.png)|[![310ms](detail-1.png)](light-310.png)|[![1572ms](detail-2.png)](light-1572.png)|[![2302ms](detail-3.png)](light-2302.png)|[![3413ms](detail-4.png)](light-3413.png)|
|深色|[![旧深](detail-5.png)](../round-5/dpi/dark-dec24-2308.png)|[![310ms](detail-6.png)](dark-310.png)|[![1562ms](detail-7.png)](dark-1562.png)|[![2310ms](detail-8.png)](dark-2310.png)|[![3404ms](detail-9.png)](dark-3404.png)|

两主题均能看到“平安”到“长津”再回到“平安”，过渡中文字淡出，两个标记均在圈外，与相邻天气分离。底部同时显示“平安夜”和“长津湖战役胜利纪念日”。[减少动画、无天气 321 ms](reduced-321.png) 与 [2313 ms](reduced-2313.png) 文件哈希相同，两条详情均在。[桌面组件](desktop-2305.png) 显示当天和未选中的双事件格，文字和右标记间距较紧，未见像素重叠。**100% 实机及本人动画评价 BLOCKED**，不以缩图替代。

## 回退、复用与阻塞

- **热开配对 BLOCKED**。保留第六轮窗口响应 FAIL，[原版](../round-6/timing.json) 18/18/18 ms，[旧候选](../round-6/native-timing.json) 180/109/158 ms，中位数 18 与 158 ms。配置与缓存不同，且未量到绘制和日期点击生效。按 [#5](https://github.com/xifeng12/li-calendar/issues/5) 不能据此确认实际交互回退或判定通过。本轮未在日常账户运行原版，未改热开路径。没有新包配对样本。
- **历史 PASS 沿用**。仅标记几何变化。[第五轮](../round-5/REVIEW.md) 19abd13 的 72/72、八项降幅 85.75%–99.25%、20 次开闭、隐藏 30 秒和 5 分钟、安装升级、普通卸载和交互、时钟正常恢复，以及[第六轮](../round-6/REVIEW.md) 向导、入口统一、150% 矮工作区、自动隐藏和未来降水均未重跑。上述成绩属于旧包，未记作本包新测。
- **本轮账户比对 PASS**。工作树外 `issue7-artifacts/round7/backup` 和 backup.json 首份备份已逐文件回读并设为只读，显示基准另存 before-display.json。配置和时钟位置与第六轮及本轮首份一致。五项格式存在性、类型、值和权限一致，无待恢复文件。旧备份未找到 User Profile 五项和 ShowSecondsInSystemClock 的历史原值。当前主格式为 24 小时制，副键仍为 12 小时制、秒数开关关闭，本轮前后一致，未猜改，历史原值和用户偏好仍待确认。144 DPI、2560×1528 工作区、非自动隐藏、Explorer 未变。四组测试配置已清理。
- 如需回退，先另存当前个人配置、正常退出并确认无待恢复文件。校验 [19abd13 原清单](../round-3/candidate.json) 后用同级 `issue7-artifacts/candidate-19abd13/` 旧安装包原位恢复，再核对菜单、进程和唯一自启。不要恢复旧 login-trial 链接。本轮未回退。

## 一次续跑安排

1. **当前账户，等用户安排中断时段**。关自启、真实登录后先采 login-off。菜单启动，一次完成 100% 矮工作区、双主题帧和减少动画、物理滚轮与 Esc、Win+D、关接管后标题和日期拖动及位置保留。复用本轮 150% 帧并听取动画反馈。恢复缩放、位置和接管，开启自启。再次真实登录采 login-on，核对来源。按安排重建 Explorer 后采 shell-rebuilt，观察延迟就绪与托盘双击。未实际出现延迟就绪时另记阻塞。
2. **可回退 Windows**。本机 Hyper-V 查询权限不足，未找到 Windows Sandbox 或可调用的本地隔离桌面。统一配置、缓存、前台、入口及收起间隔，对原版 c742501 和本包在同机分别采启动、首开和热开的绘制完成与实际日期点击生效样本及中位数。基线后还原快照。另验天气实况缺失按小时回退、无数据、地点服务单独故障、断网可用与联网恢复。现有小时回退单测通过，缺安装版故障实测。接管时异常退出、重启恢复顺序、外部编辑保护、拒绝恢复后提示及留档，再从相同快照分验权限恢复重试与卸载留档。未在当前账户注入故障。
3. **采集入口**。从仓库根目录逐阶段使用下列命令，替换阶段名。仅本机保存原始输出，回执脱敏。脚本不传候选轮次仍按第三轮。实测默认不匹配，第七轮匹配。不要提前执行登录阶段或以手工启动替代。

```powershell
& ./issue5-native-phase2-evidence/scripts/read-installed-session.ps1 -CandidateRound round-7 -Phase login-off
```

用户试用确认待本人反馈。发布附件回读待另行授权。保持 Issue 开放、PR Draft。
