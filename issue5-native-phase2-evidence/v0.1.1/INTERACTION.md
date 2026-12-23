# 松鼠日历 v0.1.1 冻结安装版交互调查

[返回验收报告](../V0.1.1-ACCEPTANCE.md) · [冻结源码](https://github.com/xifeng12/li-calendar/tree/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src) · [本次观测脚本](https://github.com/xifeng12/li-calendar/blob/b812e8e7112f4b9721da10430ce83752a5022332/issue5-native-phase2-evidence/scripts/observe-interaction.ps1)

> 历史调查，针对 `160c86b`。第二轮已撤回旧包试用，修复和同包结果见[新候选验收](../V0.1.1-ACCEPTANCE.md#round-2)。

**建议先处理配置丢失和账户格式覆盖，再安排日常账户试用。** 本轮只改验收脚本与证据，没有修复应用。以下优先级为调查建议。P1 涉及数据、系统账户或用户已明确保存的状态，P2 为误操作和可操作性，P3 为体验改进。新增功能单列，不作为 #7 的新增门槛。

## 证据如何读

- [运行 50720786114](https://github.com/xifeng12/li-calendar/actions/runs/50720786114/job/156512300423) 使用测试提交 `5a1de447e3b1945436c8d676c34120269633795d`。[已核验附件 17404696228](https://github.com/xifeng12/li-calendar/actions/runs/50720786114/artifacts/17404696228) 的 ZIP SHA256 为 `318016d082237e0eb7a5f94bd8be996235f353424e470a62c35f7ddaf9678274`。九组交互进程的路径均为安装目录，运行 EXE 哈希与历史记录中 `160c86b` 的主程序哈希一致，均正常退出且无残留。工作流绿色表示采集成功，产品行为另行判定。
- [补测 50721894089](https://github.com/xifeng12/li-calendar/actions/runs/50721894089/job/156515841307) 使用测试提交 `113d03507cf5050673f80871bae2bfd1e2377f76`。[附件 17404314351](https://github.com/xifeng12/li-calendar/actions/runs/50721894089/artifacts/17404314351) 的 ZIP SHA256 已复算为 `4bfdd275504797d0004d7a44f0037d9b99a2bbaf73b4b835d1bda22803d2b552`。补测加了第二格滚动、自定义值、真实工具栏中心点击、启动读锁与接管从关到开。12 个交互进程均正常退出。两次附带矩阵各自复算为 72 点，均未混入指定矩阵或同机结论。
- 两轮均直接下载构建 50714539329 的原安装包。托管 Windows 的干净测试账户与本机用户桌面分离。交互用例分别隔离配置和日志，测试模式跳过自启同步。窗口按 PID 匹配，滚轮和键盘为系统输入，设置按钮使用 BM_CLICK，部分动作向应用宿主发送与菜单相同的命令。它们能检验处理结果，无法证明没点过的菜单、真实登录、通知中心和 Explorer 重建。
- 下文相对源码路径均位于 [native-poc/src](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/)，与冻结源码对照。A–G 为文末的 Argus 对照，避免把另一款产品当作日历的功能清单。

## 1　设置页滚轮

**FAIL · P2 · 安装版复现。** 打开设置，分别在未聚焦悬停、已聚焦收起和展开状态向下滚动。每个格子重开一次设置，检查下拉状态及焦点。省份从河北开始，城市列表有多个真实选项。读数来自 [一格记录](interaction-50720786114/controls.json)与[连续两格记录](interaction-50721894089/controls.json)。

| 下拉框 | 收起、仅悬停，两格 | 收起、聚焦，两格 | 展开、指针在组合框上，两格 |
| --- | --- | --- | --- |
| 窗口效果 | acrylic → blur | acrylic → blur | 保持 acrylic |
| 时间格式 | HH:mm → tt h:mm:ss | HH:mm → tt h:mm:ss | 保持 HH:mm |
| 日期格式 | ddd yyyy-M-d → yyyy/M/d dddd | ddd yyyy-M-d → yyyy/M/d dddd | 保持 ddd yyyy-M-d |
| 省份 | 河北 → 山西 → 内蒙古 | 河北 → 山西 → 内蒙古 | 保持河北 |
| 城市 | 石家庄 → 唐山 → 秦皇岛 | 石家庄 → 唐山 → 秦皇岛 | 保持石家庄 |

五个收起框都能被误改。前三个默认文本第一格只让索引从 −1 变 0，第二格才改变可见值。补测 [PID 3280](interaction-50721894089/custom-wheel.json) 用非默认值，仅悬停并各滚一格，`mica`、`H:mm:ss`、`yyyy-MM-dd` 直接变为各自第一项，点击保存后写入配置。页面滚动位置未随滚轮改变。展开时通过 CB_SHOWDROPDOWN 确认列表处于展开状态，选值不变，未单独验证指针位于弹出列表内部的滚动距离。

[settings.rs 368–372、392–430、469–496](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/settings.rs#L368-L496) 创建三只可编辑组合框、两只只读列表框。父窗负责页面滚动，[surface.rs 343–354](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/surface.rs#L343-L354) 先交给默认过程，子类只改绘制。省市改变还会重填列表并滚到底。效果和格式值在保存时直接读取，省市是筛选条件，单纯改筛选不等于保存新地点。参考 B，最小修复为收起时将滚轮转给设置页，覆盖可编辑子控件，展开时保留原生列表滚动、键盘选择和 Esc。回归需断言文本与选择均未改变、页面在可滚时确实移动。

## 2　时钟接管、取消和定时重试

**FAIL · P1 · 安装版复现。** “接管任务栏时钟点击”和其他设置共用保存/取消。已有接管且开启自定义格式时，单击取消勾选就恢复原格式并移除备份，磁盘开关仍为真。保持设置窗口打开，下一次实际 30 秒 Tick 按已保存值重试。等待 32 秒，三次均记录 `taskbar_clock_enabled_after_retry`，备份和自定义格式重新出现，复选框仍为 0。未发送模拟 Tick。

| 结束动作 | PID | 关闭后的磁盘 / 账户格式 / 备份 | 证据 |
| --- | ---: | --- | --- |
| 保存 | 844 | 关 / 原格式 / 无 | [clock-save](interaction-50720786114/clock-save.json) |
| 取消 | 2884 | 开 / 自定义 / 有 | [clock-cancel](interaction-50720786114/clock-cancel.json) |
| 标题栏关闭 | 5080 | 开 / 自定义 / 有 | [clock-close](interaction-50720786114/clock-close.json) |

反方向也已验证。[PID 1568](interaction-50721894089/enable-cancel.json) 初始关闭接管且有自定义格式配置，勾选后未保存即写入五项格式并创建备份，磁盘开关仍为关，取消后原值和备份状态恢复。 本轮用格式、备份和钩子成功日志交叉判断，未在每个时间点再点击真实时钟。[历史时钟点击](screens/clock-click.png)另有实测。

[settings.rs 481–492](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/settings.rs#L481-L492) 在 BN_CLICKED 直接启停，用的是旧配置的格式。[app.rs 382–401](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/app.rs#L382-L401) 按已保存开关重试，[窗口销毁](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/settings.rs#L648-L669)再按配置对齐。参考 C、D，最小修复为把勾选保留在草稿，保存成功才执行接管，取消和关闭丢弃草稿。保留真正启动失败时的重试。用启用、停用两方向和跨 Tick 的三种结束动作验收。

## 3　保存其他设置覆盖新操作

**FAIL · P1 · 安装版复现，影响非模态设置与其他入口并用的用户。** [PID 1860](interaction-50720786114/controls.json) 打开设置时为浅色、置顶开、桌面关。用主题、置顶和托盘桌面命令切成深色、置顶关、桌面开，配置已写入，桌面 HWND 197062 可见。仅在设置内改“减少动画”并保存，三项全部退回原值，桌面窗口消失，减少动画生效。此次走相同的应用命令，未物理点开托盘菜单。

[初始化](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/settings.rs#L277-L342)一次性复制状态。[保存逻辑](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/settings.rs#L548-L618)虽先取最新配置，随后用所有旧控件覆盖。[快捷操作](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/app.rs#L632-L659)直接改共享值并写盘。参考 C，按打开时快照识别用户改过的字段，只合并这些字段到最新值。相同字段发生冲突时同步展示当前值或明确提示。

## 4　自定义格式与权限恢复

**FAIL · P1 · 安装版复现外部修改丢失。** “自定义任务栏时钟格式”未说明会改当前 Windows 账户的区域格式。隔离账户的三项时间值从 `h:mm tt`、`h:mm:ss tt`、缺失变为 `HH:mm`，两项日期值从 `M/d/yyyy`、`dddd, MMMM d, yyyy` 变为 `ddd yyyy-M-d`。读取这些设置的其他程序也可能受影响，未逐一验证。PID 5080 运行中从程序外改写 `sShortTime` 为 `H:mm:ss`，读回确认，32 秒后变回 `HH:mm`。[原始记录](interaction-50720786114/clock-close.json)使用注册表外部写入，未操作 Windows 设置页或更改系统时间。

[clock.rs 169–195](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/taskbar/clock.rs#L169-L195)只在首次应用时快照，之后[写三项时间与两项日期](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/taskbar/clock.rs#L253-L321)，[定时刷新](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/taskbar/mod.rs#L77-L90)会再写，恢复也未比较最近一次应用值。外部编辑若发生在退出前也有被旧快照覆盖的风险，此时序仅为源码推断。参考 D，说明影响范围，停止无条件定时写入。按项保存上次实际写入值，恢复前检测归属，外部改动保留并提示，用户主动决定是否再应用。

**PASS · 恢复被拒绝。** 仅在一次性 Runner 上临时拒绝当前账户对 International 键的 SetValue。PID 2000 关闭接管后出现[真实提示](interaction-50720786114/restore-denied.png)，正文明确告知备份已保留、检查权限并重启，后附英文系统错误。拒绝前和拒绝时[备份哈希](interaction-50720786114/restore-denied.json)均为 `AD3906AACEE018324461EEA427F61685AB146CCA1B0474548081A5FE80D8F74A`。恢复原 ACL 后，关闭提示时备份仍在，正常退出重试成功，[五项逐一恢复](interaction-50720786114/restoration.json)，缺失项仍缺失，备份清除。此处验证了权限恢复后退出重试，异常重启恢复沿用另一独立用例。

## 5　天气地点、开关和失败反馈

**P2 · 安装版复现状态歧义，未发现预报串城证据。** [PID 2268](interaction-50720786114/weather-settings.json) 初始天气关，已有北京坐标。选石家庄再把筛选切到北京，[下方列出北京区县，输入框仍为石家庄](interaction-50720786114/weather-filter.png)。开启并保存后实际配置为石家庄（38.04139，114.509）。关闭再打开，地点与坐标保留，两次开启均记录应用 16 天预报。筛选不自动提交本身合理，页面缺少对“筛选、待保存、现在生效”的区分。没有根据天气图标反推地点。

- **PASS 限于已验路径。** 无匹配的查询显示[请换名称](interaction-50720786114/search-result.png)。[历史日期](screens/past-day-without-forecast.png)无当日气温，其他可预报日期仍有图标。[关闭天气](screens/weather-off.png)没有天气图标与气温。未造数据，未人为断网。
- **BLOCKED / 源码推断。** 真实连接超时已在矩阵中观测，未录得断网时的前台画面，未覆盖搜索服务错误、整段空预报与冷启动离线。不能把“未找到”当作“网络失败”。[搜索逻辑](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/settings.rs#L493-L646)区分本地匹配、异步查询、无结果及异常，换省市只重填结果，改输入才清空选中项。关天气时允许改名并清零坐标，之后再开可能要求重选，尚未实测该分支。[应用预报](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/app.rs#L507-L553)检查代次及开关，失败分支只记日志。[应用设置](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/app.rs#L445-L460)即使只改其他项也清缓存，刷新失败时可能暂时丢失原预报。
- 参考 B、D 的相关项与失败重试。最小修复为分别标明当前和待保存地点、保留有效坐标，仅在实质变更时失效旧数据，区分加载、无预报、搜索无结果、失败及可重试。Argus 没有日历天气的直接对应功能。

## 6　顶部五个按钮

**P2 体验改进 · 已在冻结安装版观察。** 在 96 DPI 实际移入每个按钮中心。五个圆形按钮直径 26 DIP、中心间距 30 DIP，命中半径 14 DIP，两个相邻热区之间有约 2 DIP 间隙。[绘制](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/paint.rs#L307-L343)和[命中](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/paint.rs#L1495-L1508)共用中心，边缘范围是源码计算，未逐像素点击。

| 控件及实图 | 当前所见与操作 | 建议的最小改动 |
| --- | --- | --- |
| [主题](interaction-50720786114/toolbar-219.png) | 灰色月亮/太阳表示下一动作，悬停没有文字 | 标明“切换到深色/浅色”，统一基础亮度 |
| [置顶](interaction-50720786114/toolbar-249.png) | 开启时蓝色图钉，无文字，无法直接看出关闭会失焦收起 | 显示“已置顶，点击取消”等即时状态 |
| [通知](interaction-50720786114/toolbar-279.png) | 深色铃铛，下方出现“通知中心”。[调用 Win+N](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/taskbar/mod.rs#L94-L122)，未验证系统面板实际弹出 | 说明打开 Windows 通知中心，保留失败时的快捷键说明 |
| [设置](interaction-50720786114/toolbar-309.png) | 齿轮与铃铛明显比月亮、收起箭头深，悬停显示“设置” | 与无状态按钮使用相同图标色和提示布局 |
| [收起](interaction-50720786114/toolbar-339.png) | 灰色向下箭头，无文字，语义与退出不同 | 标明“收起到托盘”，退出保留在菜单 |

参考 G，复用统一提示和颜色，状态色只表达状态。浅色主文字约 #1C1C1C、次级约 #5D5D5D，深色分别为白色和 #CCC，[调色板](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/paint.rs#L611-L652)与静图一致。这是亮度层级差异，未据此宣称违反对比度标准。[补测 PID 6852](interaction-50721894089/navigation.json) 依次点击主题、置顶、设置中心，切至深色、取消置顶、设置出现且月历因失焦收起。重开后点击收起，月历 HWND 消失、宿主仍在。通知按钮仅测悬停和代码路径。

## 7　日期跳转、焦点与键盘

- **FAIL · P2 · 已复现。** [实际悬停图](interaction-50720786114/jump-hover.png)里“跳转日期”呈可点的蓝色。移到该文案所在的 (160,94) 单击不出对话框，回到 (108,94) 单击成功。[记录](interaction-50720786114/navigation.json)对应 12 月。标题与箭头触发悬停后，文字一侧离开热区还会丢失提示。[绘制区](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/paint.rs#L357-L365)从 x=120 或 129 开始、宽 68 DIP，[命中区](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/paint.rs#L1509-L1512)为 [16,132)，大部分提示在外。建议共享一个覆盖标题、箭头和文字的布局矩形，避免与“今”重叠。分别点 2 月和 12 月首末字回归。
- **PASS · 已实测。** Ctrl+G 可打开。日期对话框按 Tab 为输入框 1001 → 跳转 1 → 取消 2 → 输入框，Esc 关闭。另见[有效闰日](screens/leap-day.png)、[无效日期](screens/invalid-date.png)、[Esc 保留原选择](screens/after-cancel.png)及[原生模态处理](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/date_jump.rs#L23-L107)。
- **FAIL · P2 · 设置键盘路径已复现。** 设置中点击深色开关后，Tab 前后焦点均为 2004，Esc 后窗口仍在。[记录](interaction-50720786114/controls.json)与[普通消息循环](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/host/mod.rs#L106-L115)相符，设置控件虽设 WS_TABSTOP，却没有对这个非模态窗处理对话导航。参考 B，处理焦点遍历并将焦点项滚入视野，Esc 先收列表再取消设置。
- **P3 体验改进。** 月历在 12 月 23 日按右箭头，[按前](interaction-50720786114/before-arrow.png)与[按后](interaction-50720786114/after-arrow.png)文件哈希相同，日期没变。[月历键盘分支](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/popup.rs#L434-L470)专门处理 Ctrl+G，未见日期方向导航。其余方向键和月历上的完整 Tab 路径未逐键实测。按天/周移动可单独评估，不列为已承诺功能。

## 8　首次启动、托盘、桌面、置顶与退出

**P2 体验改进，局部为源码推断。** [手动启动记录](interaction-50720786114/controls.json)显示托盘已就绪、宿主已建立，最初没有弹出月历。此用例预置空白测试场景，未覆盖完全无配置的用户首次体验。[默认设置与启动](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/app.rs#L45-L69)为桌面和接管关闭、月历置顶开启，[应用启动](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/app.rs#L168-L217)不会主动显示月历。安装完成页说明了托盘入口，直接从开始菜单打开时缺少同等反馈。再次双击的[单实例分支](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/host/single_instance.rs#L24-L62)会激活现有月历。

| 入口 | 结果与局限 | 原因及最小建议 |
| --- | --- | --- |
| 托盘 | 左键切换可见性。右键“打开月历”在月历可见时可能反而收起，源码推断，未物理重现 | [菜单与命令](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/host/tray.rs#L43-L88)都走 TogglePopup。右键“打开”应走已有 ActivatePopup，或按状态改名。桌面项可显示当前状态 |
| 桌面组件 | 已实测命令显示/销毁，截图见[天气开](screens/matrix-desktop-True.png)和[关](screens/matrix-desktop-False.png)。拖动和重启后位置未复验 | [静态绘制与拖动](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/desktop.rs#L175-L267)不提供月历工具栏。说明拖动、显示/隐藏方法，避免让人预期能直接编辑日期 |
| 置顶与关闭 | [设置保存回退](interaction-50720786114/controls.json)已复现。Alt+F4 后可重开，正常退出清理成功。失焦、跨窗口层级仅部分覆盖 | [失焦处理](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/popup.rs#L476-L487)会收起未置顶且仍启用的窗口。[退出](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/app.rs#L219-L241)销毁窗口并恢复时钟。区分“置顶”“失焦收起”“退出并恢复” |

参考 A，优先让首次手动启动可被发现，登录启动保持静默。可考虑仅首次主动展示一次月历并解释托盘。完整引导向导、全局快捷键和额外组件不属于最小修复。入口偏好留待用户试用。

## 9　系统语言、主题、区域和减少动画

**源码核对 + 已见界面，P3，未切换 Windows 偏好实测。** [设置页面](screens/settings-light.png)提供深色和减少动画二态开关，默认浅色、允许动画。界面标签、[月份和星期](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/calendar/mod.rs#L105-L196)等为中文，日期输入按[固定格式](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/date_jump.rs#L14-L23)解析。Windows 本地日期用于“今天”，与按区域偏好格式化显示是两件事。月历[动画](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/app.rs#L487-L505)依据应用开关，桌面组件不播放。未在原生代码中发现自动跟随系统语言、深浅色或系统动画偏好的逻辑。参考 E，先说明当前规则、优先尊重关闭动画的系统设置。跟随系统主题、区域格式和多语言界面属于新增能力，需单独立项，保留中文历法信息。

## 10　配置读取和保存失败

**FAIL · P1 · 安装版复现。** 仅使用独立测试配置。用户看到的“已保存”和磁盘不一致，甚至只打开后正常退出也会丢失原内容。

| 故障 | 用户操作与结果 | 证据 |
| --- | --- | --- |
| JSON 不完整 | 启动未观察到提示，直接正常退出，含 dark 和 marker 的内容被浅色默认配置替代 | [启动输入](interaction-50720786114/bad-config.json) · [退出后](interaction-50720786114/after-bad-config.json) |
| 持有只读共享句柄，写入被拒 | 切深色并保存。窗口关闭，无提示，重开看到深色，磁盘仍是浅色。解除占用后正常退出，最终写成深色，不能据此声称保存时已持久化 | [保存时](interaction-50720786114/save-denied.json) · [退出后](interaction-50720786114/after-save-denied.json) |
| 有效文件被独占，启动后释放 | PID 7368 启动时读不到原文件，未见提示。解锁后读盘仍为深色、减少动画开，设置界面已用浅色。未经保存，直接退出后磁盘变成浅色、减少动画关 | [解锁后、退出前](interaction-50721894089/read-denied.json) · [退出后](interaction-50721894089/after-read-denied.json) |

[load_config / save_config](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/app.rs#L886-L922)未区分缺失、访问失败和解析失败，可能转入旧配置迁移或默认值。[设置保存](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/settings.rs#L604-L619)先改内存，建目录和直接覆盖写入的错误均未向用户传播，之后关窗。即使没改设置，[退出仍保存](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/app.rs#L219-L236)。启动时还会按回退配置同步自启，存在移除现有入口的风险。测试模式跳过自启，未实际复现这一后果。

参考 F。最小修复需区分文件不存在和不可读，不可读时不覆盖原文件、不按未知状态同步自启，损坏时先保留原件。写临时文件并校验后替换，向调用方返回错误，失败时保留用户输入和上次生效状态，提示重试。退出、主题快捷键、拖动位置等写入路径都应遵循同一条规则。

## 截图与逐帧复核

实测窗口为 **96 DPI，工作区 1024 × 728**。保留原始 PNG，不做放大替代。交互记录与矩阵来自不同运行，截图按各自 PID 对应。以下是逐张观察，静图不能证明滚轮、点按、焦点或登录。

| 图像 | 观察结果及限制 |
| --- | --- |
| [亮设置](screens/settings-light.png) · [暗设置](screens/settings-dark.png) | 两张标题栏、常规与外观开关、时间格式和省市框均可辨，左右栏对齐，当前视口未见文字相互覆盖。保存和取消在首屏之下。深色图中系统窗口按钮与客户区采用不同绘制 |
| [滚到底](interaction-50720786114/weather-filter.png) | 保存、取消完整可见，列表底端只露出下一行的上部，上沿开关随滚动被视口部分裁掉。有两层滚动范围。省市与输入文字不一致，详见第 5 项 |
| [亮日期](screens/date-light.png) · [暗日期](screens/date-dark.png) · [无效输入](screens/invalid-date.png) | 日期、示例、按钮分别完整。错误提示为一行，可读，未遮挡输入框或按钮 |
| [闰日](screens/leap-day.png) · [取消后](screens/after-cancel.png) | 浅深两张均选中 2028-02-29，圈线、星期行、宜忌换行与倒计时未冲突 |
| [天气开](screens/weather-and-dec24.png) · [天气关](screens/weather-off.png) · [历史日](screens/past-day-without-forecast.png) | 开启图中 24 日天气、日期、双标记各自可辨，两条事件、长宜、忌、倒计时和气温未重叠。关闭图无天气图标和气温。历史日无当日气温，未来格仍有天气 |
| [时钟打开](screens/clock-click.png) · [桌面](screens/desktop.png) · [矩阵桌面关](screens/matrix-desktop-False.png) · [矩阵桌面开](screens/matrix-desktop-True.png) | 月历三行长宜没有压住忌。三张桌面图的六行日期可见，带预报时小图标紧邻日期与假日标记，未见覆盖。仅看到“休”不能替代“班”验证 |
| [跳转提示](interaction-50720786114/jump-hover.png)和第 6、7 项的五张悬停、两张方向键图 | 标题和导航同行分区清楚。通知与设置提示分别出现在图标下方，没有压住下方按钮。其余三个没有提示。方向键前后选中圈相同 |
| [搜索无匹配](interaction-50720786114/search-result.png) · [权限提示](interaction-50720786114/restore-denied.png) | 均有可辨认的操作按钮，文字在区域内。恢复提示换行较紧，系统错误原文偏技术化 |
| [主题点击](interaction-50721894089/clicked-219.png) · [取消置顶](interaction-50721894089/clicked-249.png) · [打开设置](interaction-50721894089/settings-from-toolbar.png) | 2025 年 10 月深色月历中绿色“休”和 11 日红色“班”完整，未盖住日号，标记贴近选中圈。图钉从亮蓝实心变灰色空心。设置中深色开、置顶关，与操作一致 |

**12 月 24 日双事件，PID 4040，96 DPI，天气关。** 用 Ctrl+G 到 2026-12-23，向安装版发选择 24 日的命令，按计时器连续捕获窗口。链接文字采用[实际采集起点](interaction-50720786114/navigation.json)相对命令发出的毫秒值，文件名是计划偏移。它们是离散截图，不能推导实际帧率。

| [26 ms](interaction-50720786114/dec24-20.png) | [103 ms](interaction-50720786114/dec24-100.png) | [181 ms](interaction-50720786114/dec24-180.png) | [275 ms](interaction-50720786114/dec24-260.png) | [344 ms](interaction-50720786114/dec24-340.png) | [510 ms](interaction-50720786114/dec24-510.png) |
| --- | --- | --- | --- | --- | --- |
| 平安清晰 | 平安变淡 | 中间低亮度 | 长津出现 | 长津更清晰 | 回到平安 |

补测的[28](interaction-50721894089/dec24-20.png)、[105](interaction-50721894089/dec24-100.png)、[183](interaction-50721894089/dec24-180.png)、[261](interaction-50721894089/dec24-260.png)、[355](interaction-50721894089/dec24-340.png)、[511 ms](interaction-50721894089/dec24-510.png) 六帧依次为首项、淡出、低亮、第二项、回到首项、保持首项。第二轮更正：355 ms 与 511 ms 的图片内容相同，都是“平安”，SHA256 均为 `505f980be1456c0dfbe84af1984cc57b11611f38aa0df14b278285704dc44382`。两轮各六帧底部的两条完整事件、两行长宜、忌和倒计时位置稳定，格内双标与下行未见覆盖。中段格内文字短时较淡，[动画逻辑](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/paint.rs#L855-L914)在 360 ms 内切换，结束后回到第一条。是否容易读清第二个简称待用户试用。

**150% 与多高度 BLOCKED。** [月历固定客户区](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/popup.rs#L231-L264) 368 × 680 DIP 在 144 DPI 下需要 552 × 1020 物理像素，尚未算边框。[工作区算法](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/dpi.rs#L35-L58)调整起点，没有缩短窗口。高度低于所需值时存在底部越界风险，属于源码推断。设置窗口[按工作区限高](https://github.com/xifeng12/li-calendar/blob/160c86b965cea308b243eb7c9319bf58460d2a7e/native-poc/src/ui/settings.rs#L111-L119)，还需在不同高度实际滚动到首尾检查。建议优先验证较矮工作区可否点到全部操作，再判断是否需要限高或内容滚动。

## 下阶段建议

1. 优先保护原配置和外部系统格式。让控件、落盘和运行状态一致，失败保留可恢复原件。补测格式冲突、写锁持续到退出、读锁释放后退出、跨 Tick 的保存和取消。
2. 在上述保护之上处理滚轮和设置合并、跳转热区及设置键盘操作。按两种主题和实际 DPI 闭环。天气先澄清地点和失败状态，暂不扩展天气功能。
3. 首次引导、偏好跟随和日期方向导航按试用反馈另议。保持现有原生实现，现阶段不引入新框架、服务、完整引导或资源优化。

## Argus 的可借鉴做法

阅读版本为 [Ray-lea/Argus 4c04fba](https://github.com/Ray-lea/Argus/tree/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b)。以下对照来自该提交的使用说明、实现和测试，未运行 Argus 做对比实验。下文 A–G 指向逐项依据。

- **A · 首次启动和后台**　[引导文案](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/locales/zh-CN/onboarding.json#L1-L33)和[实现](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/src-gpui/src/frontend/welcome/onboarding.rs)把显示、常驻、组件分步解释，允许跳过，说明之后如何改回。[登录启动](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/docs/guide/settings/startup.md#L7-L16)说明静默启动和打开办法。[后台常驻](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/docs/guide/resident-mode.md)区分隐藏、关闭与退出，并提供键盘打开入口。
- **B · 设置与选择**　[设置页](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/docs/guide/settings.md#L5-L16)用分组、当前位置和关联开关减少查找，关闭功能时收起依赖项。[选择控件](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/src-gpui/src/frontend/widgets.rs#L1489-L1769)区分打开、移动高亮、确认和取消，列表滚动与点选分开。Esc 优先关列表，随后才轮到外层。这个设计没有证明所有版本在所有滚轮设备上的实际行为。
- **C · 当前状态与旧值冲突**　[异步设置回执及回归测试](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/src-gpui/src/frontend/backend/settings_reply.rs#L5-L43)保留较新的主题与语言，[局部设置变更](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/src-gpui/src/frontend/backend/settings_edit.rs#L94-L110)按字段合并。可借鉴“其他地方刚改的选项不受旧窗口影响”。
- **D · 系统组件与故障恢复**　[替换系统任务管理器](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/docs/guide/settings/task-manager.md#L5-L51)显示当前状态、作用范围和恢复入口，先检查归属并留恢复记录。外部撤销后展示状态，重新启用由用户决定。[快捷键冲突](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/docs/guide/settings/shortcuts.md#L5-L18)在原处给出原因和重试。日历只需借鉴冲突和恢复语义，无需引入特权服务。
- **E · 语言和偏好**　[语言与外观](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/docs/guide/settings/appearance.md#L25-L48)将界面语言、Windows 区域格式、主题分开，允许固定主题。[动画](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/docs/guide/settings/animation.md#L7-L12)参考 Windows 动画设置。日历可以保留中文农历、节气和节假日的领域规则。
- **F · 配置安全**　[读取与落盘](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/crates/argus-app/src/settings/store.rs#L333-L424)区分不存在、临时读不到和解析失败，损坏内容尝试留副本，写入通过临时文件替换。[读取失败状态](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/crates/argus-app/src/settings/store.rs#L198-L244)阻止本次运行覆盖未知内容，[用户说明](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/docs/known-issues.md)给出解除占用后重启的路径。
- **G · GUI 验收**　[窗口测试](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/scripts/ui-smoke.mjs#L1-L38)校验目标窗口归属和前台，区分固定场景与真实数据。[文字检查](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/src-gpui/src/frontend/test_control/text_audit.rs#L1-L17)分别看越界、裁切、省略，[提示控件](https://github.com/Ray-lea/Argus/blob/4c04fbac76078f5aa40b92ad9d5dd6f475fa937b/src-gpui/src/frontend/widgets.rs#L518-L568)统一字体和行高。日历采用按 PID 定位、记录焦点与几何、保存连续帧、逐图复核即可。
