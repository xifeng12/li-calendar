# 第六轮 · 试用已交付，完整验收 BLOCKED

[执行单](https://github.com/xifeng12/li-calendar/issues/7#issuecomment-7973985100) · [第五轮](../round-5/REVIEW.md) · [冻结清单](../round-3/candidate.json) · [切换记录](sessions.json) · [最终核对](checks.json)

## 当前账户交付

2026-12-23 09:07:34 +08:00，开始菜单 **松鼠日历 Native**，无附加参数。安装及运行文件 `%LOCALAPPDATA%\Programs\LiCalendarNative\li-calendar-native.exe`。PID 25168，用户身份通过，会话 1，09:07:15 从菜单手动启动。Startup 仅一个 `LiCalendarNative.lnk`，同一 EXE 加 `--autostart`。登录验证待补。

- 源码 `19abd132647b14ca2366d10f5a8c5cf27f093d08`。本地和远端起点 `912a9cdb9e4ccccbea23c296f7b3176124f4df1b`，工作区干净，native-poc 无差异。
- 原包 `../issue7-artifacts/candidate-19abd13/LiCalendar-Native-0.1.1-windows-x64-setup.exe`，1,016,761 字节。SHA256 `d83872fd5b55a460b29077cfee1a4b530aad2e43ad4fa0b208bbd09d7543c568`。同名校验文件、清单、逐字节副本及 NSIS 载荷校验通过。
- 包内 EXE 2,075,136 字节，安装、菜单、Startup 目标和实际 PID 路径对应 SHA256 均为 `1ad5f9d9326d2a79c74ade8e053fefb23e8ff331ff4e83f9a70494152657503f`。

### 多副本成因和切换 PASS

|切换前|来源和参数|SHA256|
|---|---|---|
|卸载登记及开始菜单|当前安装目录，无参数|B9F2C082F3709A132745338B0C28070D68268FD5694BC65DAA0303D71DD2AA07|
|PID 28628|native-fixes/native-poc/target/release，手动，无参数|0D5856C2236879F699C94598D53EADF7BFCC09D9052546A4B59F1A32271850DB|
|Startup|issue5-native-phase2-evidence/builds/login-trial，--autostart|D92AC294B1A40C665ADC836C894B9807E43E9CFE8B6229B35E5489515F87D780|

历史登录试验链接一直保留，手动启动开发构建又独立于安装登记。程序[保护不同目标的同名链接](../../../native-poc/src/host/autostart.rs#L51-L95)。扫描个人和公共桌面、开始菜单含 Startup、快速启动及固定快捷方式目录、Run/RunOnce、StartupApproved 和计划任务，未发现其他匹配入口或禁用记录。桌面原无此快捷方式，未新增。sessions 中 registered 表示登记匹配冻结版，旧登记实际存在。

先逐文件备份并核验 15 个文件，记录配置、接管、恢复状态、卸载登记、时间格式和权限。核实无可见编辑窗口后向旧宿主发送托盘退出命令，正常退出。仅移出已验明的旧 Startup 链接，两个开发和试验文件原位保留。升级向导会锁定原目录，临时将旧目录同盘改名，实测浏览按钮可用、系统文件夹选择框和确认后路径从默认目录变为工作区下 LiCalendarNative。取消向导，恢复旧目录，再用原包 /S 原位更新。未在所选测试路径安装。

菜单启动 PID 35280，实际设置按钮 2011 和保存 2201 分别关、开。关时配置 false、无链接和 Run，开时 true、链接及参数匹配、无 Run。最终仅一个日历进程，日志 manual、tray_ready、taskbar_clock_enabled。按[宿主及图标 ID 1](../../../native-poc/src/host/tray.rs#L20-L28) 调用 Shell_NotifyIconGetRect 返回 0，矩形 (1470,1528)–(1518,1600)。无冲突提示。未将测试模式传给试用进程。

### 补验结果

|结论|实测或限制|
|---|---|
|PASS|沿用第五轮 72/72、八项降幅、20 次开闭及隐藏 5 分钟，未重跑。|
|PASS|150% 临时工作区 2560×900，144 DPI。[月历](rain.png) (0,0)–(488,900)，[设置](shortsettings.png) (914,0)–(1646,900)，均在界内，设置有滚动条。另测个人配置月历 (2072,0)–(2560,900)。未改物理分辨率。|
|PASS|真实自动隐藏状态 0→1→0。任务栏顶边从 1528 移至 1598，原时钟点不再命中。移到屏幕下沿再移回 (2484,1563)，命中任务栏后合成点击，出现本 PID 月历 HWND 7540910，边界 (2006,509)–(2560,1531)。已恢复指针及工作区 2560×1528。物理操作另列。|
|PASS|PID 6608 用独立配置、禁用接管与自启、真实联网，收到 16 天及 16 组温度。[新加坡对照](singapore.json) 与[实图](rain.png) 的 12/24、25 日雨和 26 日雷暴、30°/23° 相符。对照为同参数独立请求。|
|FAIL|150% 选中 2026-12-24，约 2.3 秒时[浅色](../round-5/dpi/light-dec24-2302.png)和[深色](../round-5/dpi/dark-dec24-2308.png)圈底与事件图标上缘局部相交。日期和两条详情仍可辨，用户对动画可读性的评价待补。|
|BLOCKED|100% 实际缩放、物理 Esc/滚轮、Win+D、托盘双击、关闭接管时标题和日期拖动是否框选及位置保留。此前自动化见第五轮。|
|BLOCKED|两次真实登录、托盘延迟就绪、真实 Explorer 重建。未注销、重启桌面或将模拟命令计为登录。|
|BLOCKED|实况缺失回退、仅地点服务故障、断网再恢复。原构建测试日志中 current_beats_daily_and_missing_current_uses_same_hour 和 future_uses_daylight_but_keeps_precipitation 通过，缺同包故障环境。未改宿主网络、时间。|
|BLOCKED|当前账户无法查询 Hyper-V，未找到 Windows Sandbox 启动器。接管中异常终止与重启、外部格式保护、拒绝恢复提示和备份保留、权限恢复重试、卸载留存待恢复文件须在可回退隔离 Windows 验证。|

### 响应时间，单位 ms

|实际文件|宿主响应|第一次|热开 1 / 2 / 3|
|---|---:|---:|---|
|[c742501 原版](timing.json) PID 37896|1065|771|18 / 18 / 18|
|[冻结版](native-timing.json) PID 3840|385|257|180 / 109 / 158|
|[第五轮参考](../round-5/burst/burst.json)|155|132|53 / 56 / 68|

原版为 Issue 1 基线归档，哈希与原报告一致。两个计时进程均手动传 --autostart 抑制启动弹窗。Stopwatch 从创建进程前开始，核对 PID 路径后轮询各自的托盘宿主，要求 WM_NULL 响应。等待 4 秒后分别向 tray_icon_app 和 LiCalendarNativeHost 发各自托盘左键释放回调，5 ms 轮询目标 PID 可见月历并要求 WM_NULL 响应。每次显示 1 秒后收起，隐藏 300 ms 再开。完整哈希复核在计时外。原版首次尝试未取得有效样本，未计入。第五轮直接激活、存在前台遮挡，含 CIM 的 1157 ms 也不参与比较。

**启动、首次 PASS，热开无回退 FAIL**。同机本批冻结版热开中位数 158 ms，比原版多 140 ms。冻结版日志显示隐藏销毁、重开重建。原版用临时 WebView2 数据及关闭接管的配置，候选用个人配置，未独立控制缓存、后台负载及遮挡。样本各一进程，窗口响应不代表 Web 内容完全可操作，不能将差异全部归因于渲染。

### 恢复与续跑

原版基线计时意外将 International 五项写为系统默认。第一次重试覆盖了中间快照，曾误判已恢复。最终用切换前备份和首次正常退出基准交叉核对，恢复五项并广播 intl，正常退出和最终菜单重开后逐项核对值、类型、存在性和 DACL 均一致。原版还写入 International 下 User Profile 子键及 Explorer 的 ShowSecondsInSystemClock，未留这两处的事前值，无法证明完全一致，未猜测覆盖，**辅助项恢复 BLOCKED**。个人配置、时钟位置、原版配置均字节相同，无待恢复文件，Explorer PID 未变。临时天气配置和 WebView2 数据已清理。

1. 在可中断时段先关闭自启并注销登录，登录后先采 login-off。由菜单启动并开启自启，再注销登录，先采 login-on，核对 login 来源及唯一托盘。经安排后重建 Explorer，采 shell-rebuilt，并观察延迟就绪。采集用 [read-installed-session.ps1](../../scripts/read-installed-session.ps1) 的 -Phase，原始输出仅留本地。
2. 同一时段完成物理操作和 100% 显示检查，核对动画，恢复个人缩放、接管和桌面位置。另在隔离环境补故障测试。最终保持自启开启。
3. 本地回退资料在工作树同级 `issue7-artifacts/round6/backup`，校验表 `round6/backup.json`。如明确决定回退，先保存当前配置、正常退出、确认无待恢复项，再校验备份，恢复 install 文件及对应登记、菜单和所需配置。只为选定的单一版本重新设置自启，勿直接还原指向 login-trial 的冲突链接。未执行回退。

保持 #7 开放、#8 Draft。仅证据变更，未构建、打包、触发工作流或发布。
