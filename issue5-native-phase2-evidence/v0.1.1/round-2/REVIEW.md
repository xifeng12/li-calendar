# v0.1.1 第二轮安装版交互与界面复核

[回到总报告](../../V0.1.1-ACCEPTANCE.md#round-2) · [旧版问题和 Argus 对照](../INTERACTION.md) · [冻结后的安装脚本](../../../native-poc/packaging/windows/test-install.ps1) · [交互采集](../../scripts/observe-interaction.ps1) · [断言复核](../../scripts/audit-installed-interaction.py)

下列结果只认构建 [50734012380](https://github.com/xifeng12/li-calendar/actions/runs/50734012380) 的 [原始安装包清单](install/candidate.json)。复验从指定运行下载 ZIP，校验 Setup 和安装文件，再从实际进程读取路径与哈希。每台测试机独立安装。交互、时钟和显示设置只改一次性 Windows Server 2022 测试账户。测试模式隔离配置并跳过真实自启注册，登录与升级另行判定。脚本发出的宿主命令、控件消息、鼠标输入和真实系统操作分开记录。截图核对文字、间距、命中目标和工作区，操作结果以进程、控件、日志、磁盘和账户值交叉验证。相同 SHA256 的 PNG 逐一核对内容一致性，对每种不同画面查看原图。此次归档最终候选的 177 张 PNG，共 144 个不同的 SHA256，均已复核。另有两张含测试机控制台的 100% 工作区原图仅在本地保存。

## P0 配置和系统格式

| 项目 | 结论与实测 | 代码与证据 |
| --- | --- | --- |
| 区分缺失、不可读和损坏 | PASS。缺失时才尝试旧配置或默认值。独占有效配置后启动，解除锁再关提示，原文件逐字节不变。损坏的 JSON 也保留。两组均非零退出，五项账户值无变化。启动在注册自启或应用时钟前停止。 | [读取与写入](../../../native-poc/src/app/preferences.rs) · [被占用](interaction/read-denied.png)及[摘要](interaction/read-denied.json) · [损坏](interaction/bad-config.png)及[摘要](interaction/bad-config.json) |
| 保存、快捷操作与退出 | PASS。写锁期间点主题快捷入口，有[失败提示](interaction/shortcut-write-denied.png)，再次打开设置仍为浅色。设置内改深色再保存也[明确提示](interaction/save-denied.png)，[勾选和窗口保留](interaction/draft-retained.png)，原文件不变。解锁[重试](interaction/after-retry.png)后保存关闭，使用相同配置字节[重新启动](interaction/after-restart.png)仍为深色。退出不再重写整份配置。 | [写入前后](interaction/save-denied.json) · [重启](interaction/restart.json) · [统一提交逻辑](../../../native-poc/src/app.rs)。保存前比对上次磁盘内容，同目录临时文件写完同步后替换。应用失败回退，回退异常另行提示。 |
| 外部编辑 | PASS。程序外将短时间和短日期改为 `H:mm:ss` 和 `yyyy.MM.dd`。跨 32 秒、立即停用、立即退出均保留修改。仅还原仍匹配本程序写入值的项目，原先缺失的项恢复为缺失。 | [刷新后](interaction/external-tick.json) · [停用后](interaction/external-disable.json) · [退出后](interaction/external-exit-exited.json) · [格式备份与恢复](../../../native-poc/src/taskbar/clock.rs) |
| 恢复权限被拒 | PASS。在测试账户对 International 键临时拒绝 SetValue。禁用时[明确提示并保留备份](interaction/restore-denied.png)，备份哈希未变，配置未假报关闭。还原权限后正常退出，五项恢复原值，备份删除。 | [拒绝前后](interaction/restore-denied.json) · [恢复核对](interaction/restoration.json)。正常禁用、异常退出后的重启见总报告。 |

### 时钟接管草稿

**PASS**。六个独立进程都在切换后等待至少 32 秒，勾选状态保持草稿。保存前的磁盘开关、备份、五项格式及任务栏点击行为都维持原状态。仅保存使接管状态翻转。真实鼠标点的是任务栏时钟，未打开松鼠日历时只判定松鼠日历没有拦截。标题栏关闭通过 WM_CLOSE，另测了 Esc。正常退出后核对五项和备份。对比[关闭草稿](interaction/clock-draft-True-close.png)与[开启草稿](interaction/clock-draft-False-save.png)。定时器只在配置已开启且接管尚未成功时重试，已接管时只更新时钟位置。

| 原状态 → 草稿 | 操作 | 等待 | 保存或放弃前点击 | 之后点击 | 关闭后配置与备份 |
| --- | --- | ---: | --- | --- | --- |
| 开 → 关 | [保存](interaction/clock-True-save.json) | 32.011 s | 打开松鼠日历 | 未打开松鼠日历 | 关，无备份 |
| 开 → 关 | [取消](interaction/clock-True-cancel.json) | 32.002 s | 打开松鼠日历 | 打开松鼠日历 | 开，有备份 |
| 开 → 关 | [标题栏关闭](interaction/clock-True-close.json) | 32.012 s | 打开松鼠日历 | 打开松鼠日历 | 开，有备份 |
| 关 → 开 | [保存](interaction/clock-False-save.json) | 32.012 s | 未打开松鼠日历 | 打开松鼠日历 | 开，有备份 |
| 关 → 开 | [取消](interaction/clock-False-cancel.json) | 32.010 s | 未打开松鼠日历 | 未打开松鼠日历 | 关，无备份 |
| 关 → 开 | [标题栏关闭](interaction/clock-False-close.json) | 32.001 s | 未打开松鼠日历 | 未打开松鼠日历 | 关，无备份 |

## P1 误操作与设置合并

[交互运行 50734567859](https://github.com/xifeng12/li-calendar/actions/runs/50734567859/job/156555882596) · [15 组滚轮及焦点记录](interaction/controls.json) · [自定义项保存重开](interaction/custom-wheel.json) · [设置代码](../../../native-poc/src/ui/settings.rs)

| 场景 | 结果与边界 |
| --- | --- |
| 收起时悬停和聚焦 | PASS。逐个确认实际焦点及展开状态。两次向下滚动后，效果“云母”、时间 `tt h:mm:ss`、日期 `M/d/yyyy` 的文本和选中索引不变，页面位置 24 → 96 → 168。省份河北省、城市唐山市同样不变，页面位置 218 → 290 → 290。后两组第二次停在相同位置，未误选。 |
| 展开、键盘和 Esc | PASS。五项均可用向下键选择，Esc 收起当前列表。33 项省份列表在滚轮操作后首个可见索引 2 → 5 → 8，页面仍为 218。短列表无额外滚动空间时不要求换项。Esc 只验收起，保留原生列表的选择语义。 |
| 保存重开和跨入口操作 | PASS。保存后重开的窗口效果、时间和日期分别为“云母”、`H:mm:ss`、`yyyy-MM-dd`。省市是筛选条件，持久化的是实际点选的地点。设置打开时向宿主发出与快捷入口相同的主题、置顶和桌面切换命令，仅改“减少动画”再保存，结果仍为深色、不置顶、桌面开启，桌面 HWND 197022 不变。 |
| 设置键盘 | PASS。Tab 从深色主题 2004 到减少动画 2010，Shift+Tab 返回 2004。连续 Tab 滚到页面 352 并聚焦[保存按钮](interaction/tab-save.png)，有深色外框，末行完整。无展开列表时 Esc 关闭设置，未提交草稿。 |
| 日期跳转 | PASS。[2 月](interaction/jump-end-2028-02-29.png)和[12 月](interaction/jump-end-2026-12-24.png)分别点击标题、箭头、提示文字首尾，x 为 35、112、139、184，八次均取得对话框。[今](interaction/clicked-today.png)在 x=274，触发回到今天。[日期窗焦点](interaction/navigation.json)在输入框、跳转、取消之间循环，Esc 退出。Ctrl+G 打开[浅色](dialogs/date-light.png)和[深色](dialogs/date-dark.png)日期窗。[2028 闰日](dialogs/leap-day.png)有效，[2027 无效日期](dialogs/invalid-date.png)显示错误，[取消](dialogs/after-cancel.png)仍选中前一个有效日期。月历本身的方向键切日未纳入本轮。 |
| 天气地点 | PASS。[当前与待保存](interaction/weather-selection.png)为不同字段。选石家庄后[改筛北京](interaction/weather-filter.png)，石家庄草稿清空，取消后原配置仍为天气关闭、Beijing、39.9042 / 116.4074。[选北京市](interaction/weather-beijing.png)并开启，保存为 39.90359 / 116.39904。[关闭前](interaction/weather-before-disabled.png)、[重开前](interaction/weather-before-reenabled.png)与[配置](interaction/weather-settings.json)相符，关闭再开坐标不丢失。 |
| 搜索、无预报和恢复 | PASS。[无匹配](interaction/search-result.png)提供换名提示，随后可[按省市继续选择](interaction/weather-recovery.png)，实际生效的北京不受影响。[超出预报期](interaction/weather-out-of-range.png)显示“暂无预报”，没有虚构温度。真实天气请求失败及重试见下文。 |
| 地点服务故障和明确断网 | BLOCKED。已实现无匹配、离线和服务失败的不同提示。本轮地点查询实际返回无匹配，没有观察到独立的搜索服务故障或确认整机离线。未改网络或伪造服务响应。 |

## P2 设置说明和操作反馈

借鉴 [Argus 对照记录](../INTERACTION.md)中先说明影响、展示真实状态和给出恢复路径的做法。对比[原设置](../screens/settings-light.png)与[本轮设置](dialogs/settings-light.png)，桌面常驻与托盘隐藏、失焦收起、接管时钟点击和取消后恢复系统日历都在相应开关旁。自定义格式独立说明会更改当前 Windows 账户并可能影响其他应用。窗口效果显示中文名称，仍保存原配置值。

[浅色操作](interaction/toolbar-light.json)和[深色操作](interaction/toolbar-dark.json)均注入实际鼠标移动和点击。五个入口位于同一行，使用一致的圆形背景，启用的置顶使用强调色，主题和置顶的提示会随状态改变。按中心点验证，未推断每个边缘像素都命中。对照[修改前悬停](../interaction-50720786114/toolbar-279.png)。

| 按钮 | 浅色 | 深色 | 结果 |
| --- | --- | --- | --- |
| 主题 | [切换到深色](interaction/toolbar-light-219.png) | [切换到浅色](interaction/toolbar-dark-219.png) | PASS。[点击后](interaction/light-after-219.png)主题和下一动作同步改变。 |
| 置顶 | [悬停](interaction/toolbar-light-249.png) | [悬停](interaction/toolbar-dark-249.png) | PASS。取消置顶后图钉[变为空心](interaction/dark-after-249.png)，提示“置顶月历”。 |
| 通知 | [悬停](interaction/toolbar-light-279.png) | [悬停](interaction/toolbar-dark-279.png) | 提示“打开 Windows 通知中心”和点击收起 PASS。系统面板 BLOCKED。两次点击后 800 ms 的前台均为 hosted-compute-agent / ConsoleWindowClass，未看见通知中心。Win+N 的发送结果不能证明系统面板显示。 |
| 设置 | [悬停](interaction/toolbar-light-309.png) | [悬停](interaction/toolbar-dark-309.png) | PASS。打开相应的[浅色](interaction/light-settings-click.png)与[深色](interaction/dark-settings-click.png)窗口。 |
| 收起 | [悬停](interaction/toolbar-light-339.png) | [悬停](interaction/toolbar-dark-339.png) | PASS。显示“收起到托盘”，点击后月历销毁、宿主保留，可再次打开。 |

**100% PASS**。[96 DPI、1024 × 728](dialogs/dialogs.json)中，置顶月历横向范围 0–370，设置 370–858，两种主题均无重叠。[浅色末页](dialogs/settings-light-7.png)与[深色末页](dialogs/settings-dark-7.png)按钮可见。两张 100% 工作区全图已检查，背景带有测试机控制台信息，只在本地原始证据留存。仓库保留窗口原图、双窗坐标和 150% 无控制台的完整工作区截图。

## 窗口、天气与动画实图

[显示设置与适配器模式](display.json) · [150% 实测](https://github.com/xifeng12/li-calendar/actions/runs/50734570551/job/156555885248) · [100% 月历、实际时钟与桌面](https://github.com/xifeng12/li-calendar/actions/runs/50734567077/job/156555877355)

**150% PASS**。在隔离桌面用 Windows 显示设置选中 150%，逐窗读取 144 DPI。1600 × 1200、1600 × 900 两种显示模式均成功。67 条窗口记录均在对应工作区内，另有 6 张工作区原图。浅深两种主题下，置顶月历和设置外框均无交叠。浅色实际触发保存，深色触发取消，均关闭并继续跳转。矮屏时设置是滚动页，首屏最下面的说明接近可视区边缘，滚动后可继续阅读。区县列表末行完整，保存、取消均在工作区内。两种高度的日期输入框、示例和按钮均可见。

| 工作区与进程 | 整个工作区 | 窗口读数与检查 |
| --- | --- | --- |
| [1600 × 1140，PID 7416](dpi-1140/dpi.json) | [月历](dpi-1140/work-light-today.png) · [日期](dpi-1140/work-light-jump.png) · [深色双窗](dpi-1140/work-dark-settings-bottom.png) | 月历 554 × 1022，设置左界 554。日期窗左界 23。对照[修复前遮挡](retired-50732247747/work-dark-settings-bottom.png)。[浅色设置上部](dpi-1140/light-settings-top.png)与[底部](dpi-1140/light-settings-bottom.png)的账户影响说明在开关之前，效果显示为“磨砂玻璃”。 |
| [1600 × 840，PID 3112](dpi-840/dpi.json) | [月历](dpi-840/work-light-today.png) · [日期](dpi-840/work-light-jump.png) · [深色双窗](dpi-840/work-dark-settings-bottom.png) | 月历 456 × 840，设置左界 456。日期窗外框从 −26 修正到 0。[浅色](dpi-840/light-jump.png)、[深色](dpi-840/dark-jump.png)均完整。[设置首屏](dpi-840/dark-settings-top.png)可滚到[末页](dpi-840/dark-settings-bottom.png)，按钮不需移窗操作。 |

- **日期与排版 PASS**。两种高度、浅深两套主题都逐项核对了 7 列 6 行、今天与选中圈、预报图标、节假日标记和详情分隔。[闰日](dpi-840/light-2028-02-29.png)选中 29 日。[2025-10-11](dpi-1140/dark-2025-10-11.png)红色“班”和绿色“休”与日期分开。[12 月 23 日](dpi-840/dark-2026-12-23.png)长宜换三行，忌、元旦倒计时与温度各自可读。100% 下另核对[元旦长宜忌](ui/True-20270101.png)、[天气关闭](ui/False-20261224.png)、[历史日期](ui/True-20261219.png)、[桌面](life/desktop-check.png)和[点击时钟展开](ops/clock-open.png)。选中历史日期时其他有效日期仍有预报，详情不填假温度。
- **天气连接失败和恢复 PASS**。[PID 5300](ui/forecast-repeat.json) 在 05:23:17 UTC 请求失败，出现[网络连接失败，稍后重试](ui/repeat-first.png)。05:23:38 同进程应用 16 天预报和温度，[图标和气温恢复](ui/repeat-after-retry.png)。144 DPI 的 PID 3112 也从[正在获取](dpi-840/first.png)进入[连接失败](dpi-840/delayed-forecast.png)，20.31 秒后[恢复](dpi-840/light-today.png)。没有改系统网络。真实传输失败可验证这条提示与恢复路径，不能区分断网与服务超时。当天实况优先、缺失回退和未来降水用锁定的天气测试覆盖，未人为替换在线预报。
- **12 月 24 日双事件 PASS，主观阅读速度待试用**。日期格从“平安”过渡到“长津”，再回到“平安”。淡出淡入期间字色短暂变浅。底部“平安夜”“长津湖战役胜利纪念日”全程保留，两项未遮挡宜忌或温度。下表为 144 DPI 正常速度的全部连续帧，数字是实际经过毫秒。

| 工作区高度 | 主题 | 按时间查看原图 |
| ---: | --- | --- |
| 1140 | 浅色 | [51](dpi-1140/light-dec24-51.png) → [803](dpi-1140/light-dec24-803.png) → [1506](dpi-1140/light-dec24-1506.png) → [1615](dpi-1140/light-dec24-1615.png) → [1756](dpi-1140/light-dec24-1756.png) → [2303](dpi-1140/light-dec24-2303.png) → [2850](dpi-1140/light-dec24-2850.png) → [3054](dpi-1140/light-dec24-3054.png) → [3304](dpi-1140/light-dec24-3304.png) |
| 1140 | 深色 | [52](dpi-1140/dark-dec24-52.png) → [803](dpi-1140/dark-dec24-803.png) → [1507](dpi-1140/dark-dec24-1507.png) → [1600](dpi-1140/dark-dec24-1600.png) → [1757](dpi-1140/dark-dec24-1757.png) → [2305](dpi-1140/dark-dec24-2305.png) → [2852](dpi-1140/dark-dec24-2852.png) → [3055](dpi-1140/dark-dec24-3055.png) → [3305](dpi-1140/dark-dec24-3305.png) |
| 840 | 浅色 | [55](dpi-840/light-dec24-55.png) → [806](dpi-840/light-dec24-806.png) → [1510](dpi-840/light-dec24-1510.png) → [1604](dpi-840/light-dec24-1604.png) → [1760](dpi-840/light-dec24-1760.png) → [2308](dpi-840/light-dec24-2308.png) → [2856](dpi-840/light-dec24-2856.png) → [3059](dpi-840/light-dec24-3059.png) → [3310](dpi-840/light-dec24-3310.png) |
| 840 | 深色 | [55](dpi-840/dark-dec24-55.png) → [805](dpi-840/dark-dec24-805.png) → [1509](dpi-840/dark-dec24-1509.png) → [1602](dpi-840/dark-dec24-1602.png) → [1759](dpi-840/dark-dec24-1759.png) → [2306](dpi-840/dark-dec24-2306.png) → [2855](dpi-840/dark-dec24-2855.png) → [3058](dpi-840/dark-dec24-3058.png) → [3308](dpi-840/dark-dec24-3308.png) |

96 DPI [正常速度](interaction/navigation.json)共 15 帧，图片文件名是目标毫秒，链接数字是实际毫秒。第 42 至 1462 ms 可读“平安”，1619 ms 已切为“长津”，1807 至 2932 ms 有稳定停留，3042 ms 过渡返回，3214 ms 后为“平安”。[减少动画](interaction/reduced.json)的 4 帧 SHA256 完全相同，保持首项和两条完整名称。短暂的过渡帧亮度较低，阅读速度由用户试用确认。

- 正常速度　[42](interaction/dec24-40.png) → [400](interaction/dec24-400.png) → [962](interaction/dec24-950.png) → [1462](interaction/dec24-1450.png) → [1556](interaction/dec24-1550.png) → [1619](interaction/dec24-1610.png) → [1681](interaction/dec24-1680.png) → [1807](interaction/dec24-1800.png) → [2151](interaction/dec24-2150.png) → [2604](interaction/dec24-2600.png) → [2932](interaction/dec24-2920.png) → [3042](interaction/dec24-3030.png) → [3120](interaction/dec24-3110.png) → [3214](interaction/dec24-3200.png) → [3401](interaction/dec24-3400.png)
- 减少动画　[93](interaction/reduced-80.png) → [1750](interaction/reduced-1750.png) → [2663](interaction/reduced-2650.png) → [3351](interaction/reduced-3350.png)
