# 第四轮 Windows 安装版验收

[执行单](https://github.com/xifeng12/li-calendar/issues/7#issuecomment-7951810555) · [第三轮报告](../round-3/REVIEW.md) · [冻结清单](../round-3/candidate.json)

**安装版技术验收 BLOCKED。** Windows 11 24H2（26100）仅有一个启用的本地账户和一个活动控制台会话，均属日常用户，已有一个日历实例。没有已确认可登录、可回退的隔离桌面。未找到 Windows Sandbox、VBoxManage 或 vmrun，当前权限不能列举 Hyper-V 虚拟机。未提权、创建账户、切换登录、结束用户进程、重启 Explorer 或更改系统时间、网络及缩放。

## 本轮实测

- PASS [原件与副本](identity.json)。原 PR 分支起点 `233150d481300c5c007499be19707cfce231f048`，产品源码 `19abd132647b14ca2366d10f5a8c5cf27f093d08`，包含 6f99b8b 的接入改动。未改产品和安装器，未重编或重包。
- 原件 `../issue7-artifacts/candidate-19abd13/LiCalendar-Native-0.1.1-windows-x64-setup.exe`。副本在 `../issue7-artifacts/round4/candidate-19abd13/`。两处独立核对 candidate.json、同名 .sha256、Setup 文件和 NSIS 内主程序。
- Setup 1,016,761 字节，SHA256 `d83872fd5b55a460b29077cfee1a4b530aad2e43ad4fa0b208bbd09d7543c568`。
- 包内和打包前 EXE 2,075,136 字节，SHA256 `1ad5f9d9326d2a79c74ade8e053fefb23e8ff331ff4e83f9a70494152657503f`。安装文件和运行 PID 尚未取得。
- PASS 升级源 `../issue7-artifacts/upgrade-source/` 中 v0.1.0 Setup 校验，SHA256 `f1efbb09d4ada2f2072adce36d99be0d1886370fe774c893c0570e88bd892790`。升级行为待测。
- PASS [Windows PowerShell 5.1 拒绝路径](guard.txt)。7 个脚本解析和 5 个辅助类编译通过。即使声明隔离，当前用户仍被拒绝。直接调用观察脚本被拒绝。保护检查前后五项格式及 DACL 一致。未启动测试实例，未执行权限写入或还原演练。
- PASS [审计单测](../../scripts/test_installed_audit.py) 3 项，通过合成记录验证默认及中文含空格路径、身份与摘要、采样资格、缺点及降幅门槛。两个正式审计入口均拒绝旧候选清单。缺少 smoke 记录返回 BLOCKED。[历史回放](replay.json) 按预期返回失败，检出效果、时间、日期、省、市五处 Esc 缺陷。以上均不计入安装版成绩。
- FAIL 本轮未确认候选产品缺陷。以下没有取得实测的项目均保持 BLOCKED。没有本轮安装版启动日志、PID、真实输入截图或连续帧，未引用旧成绩。

## 同包待验项目

|状态|范围|缺少的证据|
|---|---|---|
|BLOCKED|安装与启动|默认及中文含空格目录、干净安装、启动采集退出、原位重装、旧版开自启升级、配置与 Run 迁移、Startup 目标和参数、开始菜单及登录 PID 的路径时间与摘要|
|BLOCKED|登录及托盘|自启开关各一次真实注销登录、唯一实例、托盘延迟就绪、Explorer 重建、重复双击和 Alt+F4 重开|
|BLOCKED|配置与接管|锁定、损坏、写入失败和重试，双向草稿各等至少 32 秒、保存取消及标题栏关闭，五项格式、外部编辑、正常和异常恢复、拒绝恢复与重试|
|BLOCKED|鼠标与桌面|时钟开合、遮挡、全屏、自动隐藏、拖入拖出及通知中心，关闭接管后标题和日期拖动、框选、位置、Win+D 与置顶|
|BLOCKED|真实前台 Esc 与滚轮|五控件分别鼠标和键盘展开改值，两次 Esc 的文本、索引、搜索、地点坐标、其他草稿及落盘，减少动画单改重启，跨入口状态、滚轮、Enter 和点击|
|BLOCKED|日期与天气|远月两次 30 秒 Tick、跨日恢复、受控日期与真实联网分列，实况回退、降水、地点搜索与保存、无匹配、离线和独立服务失败恢复|
|BLOCKED|界面|跳转、闰日、无效输入、Tab、五按钮，100% 和 150% 高矮工作区，浅深主题、双效果激活失焦关闭，逐图核对七列六行、休班、长宜忌、倒计时、设置、日期窗口和 12/24 双事件连续帧及减少动画|
|BLOCKED|性能与退出|冷启动、首次及热开可交互、空闲 CPU、瞬态峰值、开闭 20 次、隐藏 30 秒和满 5 分钟、重开及退出残留|
|BLOCKED|卸载和回退|自启开启后正常退出卸载，核对入口、进程、五项格式、个人配置、待恢复备份和其他副本入口|

### 原机资源

[空采集目录审计](matrix.json) 为 0/72。沿用 [c742501 同机基线](../../RESOURCE-SUMMARY.json)，单位 MiB。每组 3 个独立进程各 6 点，核对桌面可见性及预报应用。仅在同机 72 点齐全后计算八项降幅，每项至少 50%。

|场景|PB 基线|候选 PB|降幅|PWS 基线|候选 PWS|降幅|状态|
|---|---:|---:|---:|---:|---:|---:|---|
|托盘天气关|285.43|—|—|210.31|—|—|BLOCKED|
|托盘天气开|285.43|—|—|210.31|—|—|BLOCKED|
|桌面天气关|290.02|—|—|202.08|—|—|BLOCKED|
|桌面天气开|290.02|—|—|202.08|—|—|BLOCKED|

## 续跑与回退

请在原机提供独立普通本地测试账户和已验证的回退点，登录该账户的可交互控制台，在该桌面打开本工作树。确保能读取工作树、原件、副本及日常用户拥有的 `../issue7-artifacts/round4/protected.sid`，保留日常会话。不要复制替换身份文件。需要测试用户实际注销和登录时只操作该账户。

从工作树根目录按阶段运行，每次使用独立 x64 Windows PowerShell 5.1 进程。先检查，确认干净环境并用 read-installed-session.ps1 记录 before 后安装，安装结束取消自动启动，再执行 smoke。

```powershell
$s = 'issue5-native-phase2-evidence/scripts'
$entry = "$s/run-local-acceptance.ps1"
powershell.exe -NoProfile -File $entry -Mode check -IsolatedWindowsAccount
powershell.exe -NoProfile -File $entry -Mode install -IsolatedWindowsAccount
powershell.exe -NoProfile -File $entry -Mode smoke -IsolatedWindowsAccount
```

1. smoke 通过后分别覆盖目录和重装。另从干净回退点安装已验 v0.1.0，开启自启，退出后用同一副本升级。用 `read-installed-session.ps1 -Phase` 分段保存 before、old、upgraded、start-menu、login-on、shell-rebuilt、login-off、uninstalled。真实登录和手工操作独立记录，脚本发送的消息及合成输入均不能替代。
2. 同一入口分别运行 interaction、widget、day、dialogs、ui、life、burst、recovery。dpi 用 `-ExpectedDpi 96` 和 `-ExpectedDpi 144`，记录实际工作区。matrix 仅在确认基线硬件后加 `-OriginalMachine`。脚本成功仍需逐项核实上表的真实行为。
3. clock、ops、crash 仅在隔离恢复条件确认后附 `-RecoveryReference` 指明实际回退点。检查 account-before、account-after、cleanup 和失败备份。若权限、格式或进程未恢复，停止写入，保留证据并恢复隔离环境，复核后再继续。最终卸载在其他测试完成后进行。
4. 原始输出留在测试账户的 `%LOCALAPPDATA%\LiCalendarAcceptance`。交互合审使用 `python -B "$s/audit-installed-interaction.py" <普通目录> --clock-folder <接管目录> --candidate ../issue7-artifacts/round4/candidate-19abd13/candidate.json`，资源使用 `audit-frozen-matrix.py <矩阵目录> --original-machine` 并传相同的 `--candidate`。仅提交已脱敏的记录和截图。

用户试用待本人确认。发布附件回读留待另行授权上传后执行。
