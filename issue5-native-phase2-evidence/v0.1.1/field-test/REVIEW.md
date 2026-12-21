# v0.1.1 试用反馈复验

[验收总表](../../V0.1.1-ACCEPTANCE.md#field-test) · [源码与构建](https://github.com/xifeng12/li-calendar/actions/runs/50740350262) · [安装包身份](install/candidate.json) · [安装向导操作](../../../native-poc/packaging/windows/test-directory.ps1) · [桌面鼠标输入](../../scripts/observe-widget.ps1)

## 两条反馈的范围

- **选择安装位置**。原版使用目录页，上一份原生安装器从欢迎页直接进入安装。旧测试只走静默安装，没覆盖这一页。现有 [NSIS 向导](../../../native-poc/packaging/windows/setup.nsi) 恢复了当前账户的路径选择。默认位置不变。检查同名文件和写入权限，已有注册安装时保留原路径并提示换目录的方法，避免把自启留在旧位置。
- **未接管时桌面日历拖不动**。用户指的是桌面组件。对照运行使用上一份 `315c325` 安装包。[单独显示桌面组件](https://github.com/xifeng12/li-calendar/actions/runs/50739153469)时，接管关和开两种情况下，标题、边缘、日期格均能拖动。[先打开默认置顶月历再开启桌面组件](https://github.com/xifeng12/li-calendar/actions/runs/50739786811)则失败。无时钟定位信息时，月历从 (0, 0) 到 (370, 682)，组件从 (80, 80) 到 (450, 482)。重叠 290 × 402 像素，鼠标点 (140, 104) 命中前面的月历。实测脚本因此拒绝发送按下事件。[重叠截图](before/widget-pinned-uncovered-before.png) · [旧包 PID 4628](before/widget-pinned.json)。
- **修复与验证边界**。[月历](../../../native-poc/src/ui/popup.rs)在工作区足够时移到不遮挡组件的另一侧。[桌面组件](../../../native-poc/src/ui/desktop.rs)定位在 Explorer 图标层上方，整个组件交给 Windows 原生移动，结束后保存位置。不修改任务栏时钟开关。已确认的遮挡与用户提到的 Windows 桌面框选可能有不同成因。测试机为 Windows Server 2022，未直接复现用户 Windows 11 上桌面框选的表现。没有操控用户的日常实例。

## 安装向导

首次打开[欢迎页](install/choose-welcome.png)，在[选择安装位置](install/choose-directory.png)可见默认路径、“浏览”和“安装”。长路径在单行输入框内横向滚动。点击[浏览](install/choose-browse.png)后出现系统目录选择器，取消后可直接[输入含中文和空格的路径](install/choose-selected.png)，[完成页](install/choose-finish.png)启动勾选可取消。文件夹选择器的系统按钮使用测试系统的英文，向导正文为中文。

[首次运行 50740973099](https://github.com/xifeng12/li-calendar/actions/runs/50740973099)已经完成安装，但读取自启链接时报路径不符。原包[再次复核 50741181035](https://github.com/xifeng12/li-calendar/actions/runs/50741181035)时，[同一快捷方式的两个读数](install/custom-shortcut.json)显示 WScript 将中文显示为 `?? ??`，ShellLink 正确读取 `D:\a\_temp\松鼠 日历\li-calendar-native.exe` 和参数 `--autostart`。已改用后者核验并加上实际启动。以下三个进程路径和哈希均一致。

| 入口 | 证据 | 结论 |
| --- | --- | --- |
| 新目录开始菜单 | [PID 2904](install/custom-start-menu.json) | PASS |
| 直接打开启动文件夹的链接 | [PID 3376](install/custom-startup-shortcut.json) | PASS，仅验证链接启动 |
| [同版本覆盖原位置](install/upgrade-directory.png)后直接打开链接 | [PID 708](install/custom-upgrade-shortcut.json) | PASS，目录只读，顶部有换目录说明。卸载后无应用启动入口。 |

## 拖动

开启桌面日历的命令与托盘菜单共用。每次按下前用 WindowFromPoint 核对目标，系统鼠标输入按下、移动、松开。每步比对预期位移、实际窗口位置、磁盘坐标、释放后再次移入的位置及接管开关。重开指隐藏和重新显示桌面组件。

| 缩放和环境 | 置顶月历打开、时钟接管关 | 接管关 / 开，独立拖动三处 |
| --- | --- | --- |
| 100% · [50741181035](https://github.com/xifeng12/li-calendar/actions/runs/50741181035) | [PID 4576](widget-96/widget-pinned.json) 月历左边从 0 移至 654，[拖动前](widget-96/widget-pinned-uncovered-before.png) → [拖动后](widget-96/widget-pinned-uncovered-after.png) | [关 PID 2276](widget-96/widget-False.json) / [开 PID 7908](widget-96/widget-True.json)，[日期格移动前](widget-96/widget-False-cell-before.png) → [移动后](widget-96/widget-False-cell-after.png) |
| 150% · [50741969885](https://github.com/xifeng12/li-calendar/actions/runs/50741969885) | [PID 5128](widget-144/widget-pinned.json) 月历左边从 0 移至 1144，[拖动前](widget-144/widget-pinned-uncovered-before.png) → [拖动后](widget-144/widget-pinned-uncovered-after.png) | [关 PID 5844](widget-144/widget-False.json) / [开 PID 3144](widget-144/widget-True.json)，[边缘快速移出前](widget-144/widget-False-edge-before.png) → [移出后](widget-144/widget-False-edge-after.png) |

两种缩放下，原来被挡住的 (140, 104) 均能直接按住，组件左上角从 (80, 80) 移至 (128, 120)。单独显示组件时，先从标题拖至 (188, 140)，再从右边缘一次快速移出 104 × 52 像素，组件到 (292, 192)，最后按住日期格移至 (132, 112)。四次独立重开后均为 (132, 112)。日志中仅开启接管的进程启用了时钟。松开后移回组件没有继续跟随，退出无残留。以上为隔离 Windows 桌面实际输入和窗口测量，用户本机是否仍会框选待确认。

在两次 1600 像素宽的 150% 托管桌面上，Windows 的临时分页文件提示挡住了桌面组件右下角，未挡住所测按下位置。以上 150% 拖动证据只用来确认实际命中、位移和保存。

### 150% 宽屏最右列 · PASS

[首次宽屏任务](https://github.com/xifeng12/li-calendar/actions/runs/50744616476)虽显示成功，却没有最右列的日志，截图只覆盖 1280 × 680。脚本在声明 DPI 感知前读了工作区宽度，跳过该用例。此轮不计入最右列验收。[改正检查顺序](https://github.com/xifeng12/li-calendar/commit/a9e29408a9eee9367fe44d7ebfa24ff20c07e7fb)后，缺少该记录会直接失败。

[复测 50745919306](https://github.com/xifeng12/li-calendar/actions/runs/50745919306/job/156591565818)跳过构建，下载同一份原包。[分辨率](wide/display.json)为 1920 × 1080，工作区为 1920 × 1020。打开置顶月历、接管关闭，[PID 7812](wide/widget-right.json)从最右侧 12 月 27 日格内的 (584, 514) 按下，向左 48、向下 40 像素后松开。组件左上角从 (80, 80) 到 (32, 120)，磁盘坐标和鼠标移回后的坐标一致。月历留在右侧 x = 1367。两张原图中组件七列六行均可见，无系统提示遮挡，也没有桌面框选矩形。

[最右列拖动前](wide/widget-right-sunday-before.png) → [拖动后](wide/widget-right-sunday-after.png) · [置顶月历与标题拖动](wide/widget-pinned.json) · [接管关](wide/widget-False.json) · [接管开](wide/widget-True.json) · [日期格前](wide/widget-False-cell-before.png) → [日期格后](wide/widget-False-cell-after.png)

独立进程 2068 和 1116 再次完成标题、边缘、日期格拖动，重新打开仍为 (132, 112)。四个进程均正常退出，未残留。以上是实际鼠标事件驱动的安装版复验，尚不能代签用户 Windows 11 上的手动试用。

## 同包交互与视觉复验

[同包交互 50740983602](https://github.com/xifeng12/li-calendar/actions/runs/50740983602)的[独立复核](../../scripts/audit-installed-interaction.py)未报告失败。下列图像是本次安装后重新采集的窗口。另有两张 100% 双窗工作区截图含测试机控制台信息，已查看，仅本地保存。

| 实测 | 结论与证据 |
| --- | --- |
| 配置与系统格式 | PASS。[独占读锁](interaction/read-denied.png)、[损坏文件](interaction/bad-config.png)和[写锁](interaction/save-denied.png)均有提示。写失败后[草稿保留](interaction/draft-retained.png)，解锁重试、重启核对成功。外部更改在[跨过定时刷新](interaction/external-tick.json)、[禁用](interaction/external-disable.json)和[退出](interaction/external-exit-exited.json)均保留。恢复权限被拒有[提示](interaction/restore-denied.png)与备份，[重试](interaction/restoration.json)成功。 |
| 时钟 | PASS。启用草稿分别[保存](interaction/clock-False-save.json)、[取消](interaction/clock-False-cancel.json)、[关闭](interaction/clock-False-close.json)，禁用草稿分别[保存](interaction/clock-True-save.json)、[取消](interaction/clock-True-cancel.json)、[关闭](interaction/clock-True-close.json)，每个进程都等满 32 秒。仅保存使实际点击、配置及备份翻转。 |
| 交互与地点 | PASS。[15 组下拉框状态、跨入口修改和焦点](interaction/controls.json)及[保存重开](interaction/custom-wheel.json)符合预期。Tab 可滚到[保存](interaction/tab-save.png)。[选择、改筛、取消、保存和重新开天气](interaction/weather-settings.json)坐标一致。[无匹配](interaction/search-result.png)可继续[按地区选择](interaction/weather-recovery.png)。[超期](interaction/weather-out-of-range.png)无假温度。 |
| 设置、日期与工具栏 | PASS。[浅色](dialogs/settings-light.png)和[深色](dialogs/settings-dark.png)均可见拖动说明。[底部](dialogs/settings-dark-7.png)可见保存、取消及完整列表项。月份标题与提示首尾点击、Ctrl+G、[闰日](dialogs/leap-day.png)、[无效输入](dialogs/invalid-date.png)、[取消](dialogs/after-cancel.png)已复核。主题、置顶、设置和收起可用。通知提示可见，点击后日历收起，但[浅色](interaction/toolbar-light.json)和[深色](interaction/toolbar-dark.json)记录均是测试机控制台在前台，Windows 通知中心显示 BLOCKED。 |
| 双事件 | PASS，主观速度待用户试用。两项完整名称一直留在详情。日期格由“平安”过渡到“长津”再回到“平安”，过渡中颜色短暂变浅。[减少动画](interaction/reduced.json)四帧相同。 |

96 DPI，链接为[实际毫秒](interaction/navigation.json)，文件名为计划毫秒。[42](interaction/dec24-40.png) → [400](interaction/dec24-400.png) → [963](interaction/dec24-950.png) → [1463](interaction/dec24-1450.png) → [1557](interaction/dec24-1550.png) → [1612](interaction/dec24-1610.png) → [1682](interaction/dec24-1680.png) → [1807](interaction/dec24-1800.png) → [2152](interaction/dec24-2150.png) → [2600](interaction/dec24-2600.png) → [2934](interaction/dec24-2920.png) → [3043](interaction/dec24-3030.png) → [3121](interaction/dec24-3110.png) → [3215](interaction/dec24-3200.png) → [3402](interaction/dec24-3400.png)。

## 150% 月历和设置窗口

[同包复验 50741969885](https://github.com/xifeng12/li-calendar/actions/runs/50741969885)使用 Windows 显示设置选择 150%，[实际分辨率](display.json)为 1600 × 900 和 1600 × 1200。核对了 67 条窗口记录与 6 张工作区原图，均为 144 DPI。与 100% 证据相同，对内容哈希完全一致的帧复用读图结果。系统属性弹窗在部分工作区截图的背景中可见，未遮住月历的操作区域或设置、跳转窗口。托管机未修改分页文件配置。

- 840 像素工作区的月历为 456 × 840，1140 像素工作区为 554 × 1022。浅深主题下设置均在月历右侧，边框相邻，没有遮住月历按钮。七列六行、选中圈、10 月 11 日“班”和国庆“休”可辨。12 月 23 日的宜分三行显示，忌、倒计时与温度各有空间，未见文字互盖。闰日跳转后高亮 29 日，超期天气显示暂无预报。
- 矮屏设置首屏的时钟说明第二行贴近滚动视口下沿，需向下滚动才能完整阅读。其下开关也要滚动后才能操作。两种高度滚到末尾都可见列表中完整的五行、地点提示、保存和取消。未见永久裁切、按钮越界或日期对话框无法操作。当天预报在 PID 1108 中从[获取中](dpi-840/first.png)到[网络连接失败](dpi-840/delayed-forecast.png)，20.315 秒后日志记录应用了 16 天温度，[界面恢复](dpi-840/light-today.png)。
- 下列四组 12 月 24 日连续帧按实际毫秒排列。约 1.5 秒时“平安”变淡，约 1.76 秒“长津”已清晰，约 3.3 秒回到“平安”。详情始终分两行显示“平安夜”和“长津湖战役胜利纪念日”。没有把短暂淡出当成事件丢失。

### 1600 × 840 · [PID 1108](dpi-840/dpi.json)

浅色　[今天](dpi-840/light-today.png) · [设置顶部](dpi-840/light-settings-top.png) · [设置底部](dpi-840/light-settings-bottom.png) · [跳转](dpi-840/light-jump.png) · [闰日](dpi-840/light-2028-02-29.png) · [休班](dpi-840/light-2025-10-11.png) · [长宜忌](dpi-840/light-2026-12-23.png)

[54](dpi-840/light-dec24-54.png) → [805](dpi-840/light-dec24-805.png) → [1508](dpi-840/light-dec24-1508.png) → [1602](dpi-840/light-dec24-1602.png) → [1758](dpi-840/light-dec24-1758.png) → [2305](dpi-840/light-dec24-2305.png) → [2852](dpi-840/light-dec24-2852.png) → [3055](dpi-840/light-dec24-3055.png) → [3305](dpi-840/light-dec24-3305.png)

深色　[今天](dpi-840/dark-today.png) · [设置顶部](dpi-840/dark-settings-top.png) · [设置底部](dpi-840/dark-settings-bottom.png) · [跳转](dpi-840/dark-jump.png) · [闰日](dpi-840/dark-2028-02-29.png) · [休班](dpi-840/dark-2025-10-11.png) · [长宜忌](dpi-840/dark-2026-12-23.png)

[54](dpi-840/dark-dec24-54.png) → [804](dpi-840/dark-dec24-804.png) → [1508](dpi-840/dark-dec24-1508.png) → [1617](dpi-840/dark-dec24-1617.png) → [1758](dpi-840/dark-dec24-1758.png) → [2305](dpi-840/dark-dec24-2305.png) → [2853](dpi-840/dark-dec24-2853.png) → [3056](dpi-840/dark-dec24-3056.png) → [3306](dpi-840/dark-dec24-3306.png)

工作区原图　[今天](dpi-840/work-light-today.png) · [日历与设置](dpi-840/work-dark-settings-bottom.png) · [跳转窗口](dpi-840/work-light-jump.png)

### 1600 × 1140 · [PID 7092](dpi-1140/dpi.json)

浅色　[今天](dpi-1140/light-today.png) · [设置顶部](dpi-1140/light-settings-top.png) · [设置底部](dpi-1140/light-settings-bottom.png) · [跳转](dpi-1140/light-jump.png) · [闰日](dpi-1140/light-2028-02-29.png) · [休班](dpi-1140/light-2025-10-11.png) · [长宜忌](dpi-1140/light-2026-12-23.png)

[52](dpi-1140/light-dec24-52.png) → [803](dpi-1140/light-dec24-803.png) → [1507](dpi-1140/light-dec24-1507.png) → [1600](dpi-1140/light-dec24-1600.png) → [1757](dpi-1140/light-dec24-1757.png) → [2305](dpi-1140/light-dec24-2305.png) → [2852](dpi-1140/light-dec24-2852.png) → [3055](dpi-1140/light-dec24-3055.png) → [3306](dpi-1140/light-dec24-3306.png)

深色　[今天](dpi-1140/dark-today.png) · [设置顶部](dpi-1140/dark-settings-top.png) · [设置底部](dpi-1140/dark-settings-bottom.png) · [跳转](dpi-1140/dark-jump.png) · [闰日](dpi-1140/dark-2028-02-29.png) · [休班](dpi-1140/dark-2025-10-11.png) · [长宜忌](dpi-1140/dark-2026-12-23.png)

[52](dpi-1140/dark-dec24-52.png) → [802](dpi-1140/dark-dec24-802.png) → [1506](dpi-1140/dark-dec24-1506.png) → [1600](dpi-1140/dark-dec24-1600.png) → [1756](dpi-1140/dark-dec24-1756.png) → [2303](dpi-1140/dark-dec24-2303.png) → [2850](dpi-1140/dark-dec24-2850.png) → [3054](dpi-1140/dark-dec24-3054.png) → [3304](dpi-1140/dark-dec24-3304.png)

工作区原图　[今天](dpi-1140/work-light-today.png) · [日历与设置](dpi-1140/work-dark-settings-bottom.png) · [跳转窗口](dpi-1140/work-light-jump.png)
