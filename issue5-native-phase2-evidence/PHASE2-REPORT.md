# Issue #5 · 天气布局与同一 Release 实测

**等待用户最终试用确认。** [复核 7858463810](https://github.com/xifeng12/li-calendar/issues/5#issuecomment-7858463810) 的阶段结论保留。[PR #6](https://github.com/xifeng12/li-calendar/pull/6) 维持 Draft，未合并、未发布。

| 交付 | 2026-12-19 · Windows x64 |
|---|---|
| 分支 | `codex/issue5-native-calendar-phase2` |
| 代码 | [710982f](https://github.com/xifeng12/li-calendar/commit/710982ffd68d4719c41ee4032cfe61cb2ac3370d) · 第一阶段冻结 `639efd4` · 原版 `c742501` |
| 本地 Release | `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe` |
| SHA256 | `D79C7BFB8092480EE3A53A875F708066EF7FE5A501D2AF9B4E55C54E31CA34D7` |
| 入口 | [试用说明](USER-TEST.md) · [校验值](EXE-SHA256.txt) · [本轮原始记录](release-check/) |

## 天气与日历同格

仅修改 [paint_month](../native-poc/src/ui/paint.rs)。有预报的格子从实际左上角定位晴、云等图形，弹窗使用 16 DIP，桌面上限为格高的三分之一。日期内容向右下留出间距，圆环依据图标距离、格边及下方双事件标记限位。文字框始终保留原宽，避免桌面三字标题换行裁切。无预报的格子沿用原布局。窗口尺寸、页脚、动画、数据和控制逻辑未改。

150%（144 DPI）实际窗口，使用北京坐标 39.9042、116.4074，通过 Open-Meteo 返回 16 天图标及温度。[天气开日志](release-check/ui-True.json) · [天气关日志](release-check/ui-False.json)

| 选中日 | 开 | 关 | 完整窗口目检 |
|---|---|---|---|
| 12 月 19 日 | [开](release-check/True-20261219.png) | [关](release-check/False-20261219.png) | 云图与今天底色、数字及农历分开 |
| 12 月 24 日 | [开](release-check/True-20261224.png) | [关](release-check/False-20261224.png) | 云图在圆环外，双标记可见，详情两项分行 |
| 跨月 1 月 1 日 | [开](release-check/True-20270101.png) | [关](release-check/False-20270101.png) | 晴天与“休”分居两角，元旦节三字完整 |

预报期没有调班日。“班”与“休”共用角标位置、尺寸及绘制路径，仅颜色与文字不同。“班”同格仅核对代码，未取得实况截图。之前接受的 [P0](P0-EVIDENCE.md)、[功能清单](FEATURE-INVENTORY.md)、oracle 和 [节日动画](final/UX-RETEST-HASHES.json) 保留为历史证据。`final/` 和旧 `ROUNDS-SUMMARY.json` 属历史版本，不参与本次统计。

## 资源

[原版三轮数据](../issue3-native-poc-evidence/SUMMARY.json) 来自同机原版进程树。复核本地三轮共 36 条基线记录，PWS 来源均为 WMI WorkingSetPrivate。托盘 PB/PWS 为 285.43/210.31 MiB，桌面为 290.02/202.08 MiB。

| 场景 | 第 1 轮 | 第 2 轮 | 第 3 轮 | 均值 PB/PWS（MiB） | 降幅 PB/PWS |
|---|---|---|---|---|---|
| 托盘关 | 2.59 / 2.01 | 2.66 / 2.05 | 2.64 / 2.04 | 2.63 / 2.04 | 99.08% / 99.03% |
| 托盘开 | 2.73 / 1.94 | 3.02 / 2.29 | 3.55 / 2.43 | 3.10 / 2.22 | 98.91% / 98.94% |
| 桌面关 | 39.49 / 24.38 | 39.53 / 24.55 | 39.48 / 24.49 | 39.50 / 24.47 | 86.38% / 87.89% |
| 桌面开 | 41.06 / 25.80 | 41.02 / 25.79 | 41.16 / 25.88 | 41.08 / 25.82 | 85.84% / 87.22% |

开关指天气。每轮每组新建进程，稳定后采 6 次，共 72 点。托盘无弹窗，桌面组件实际显示（[开](release-check/desktop-True.png) · [关](release-check/desktop-False.png)）。各点均为单进程，无子进程。天气开启的六次运行均在首个采样点前应用 16 天预报。用 PrivateMemorySize64 和 WMI WorkingSetPrivate 分别计量，先算每轮均值再跨轮平均，按两位小数与基线独立比较。最低降幅 **85.84%**，四组各两项均超过 50%。每轮首尾的累计 CPU 时间差均为 0 ms，受计时精度和窗口长度限制。

## 20 次开闭及连续隐藏

[生命周期原始记录](release-check/life.json) 包含 20 组开闭耗时、逐次销毁日志、11 个隐藏观测点及退出记录。开启天气，桌面关闭。通过宿主命令触发，按 PID 枚举实际弹窗。首次可见 5 ms，其余 19 次平均 18.42 ms，销毁平均 26.85 ms。可见耗时只统计到 HWND 可见，消息响应另测。

| 时点 | PB / PWS（MiB） | 句柄数 |
|---|---|---|
| 第 1 次打开 | 61.41 / 44.05 | 510 |
| 第 10 次打开 | 62.62 / 46.54 | 535 |
| 第 20 次打开 | 62.61 / 46.54 | 562 |
| 隐藏 0.699 s | 39.92 / 36.65 | 509 |
| 隐藏 30.732 s | 22.79 / 19.52 | 510 |
| 隐藏 302.458 s | 22.64 / 19.46 | 504 |

第 10 至 20 次打开的 PB/PWS 基本持平。打开阶段句柄增加，隐藏后回落。09:54:05.695 最后一次销毁，09:59:08.270 再次创建，09:59:08.314 记录显示。期间约每 30 秒检查一次，弹窗句柄始终为 0，进程 CPU 累计增加 31.25 ms，日志无新预报应用。进程正常退出，退出码 0，残留 0。日志记录的是预报应用，无法据此统计 HTTP 请求次数。

## 启动、瞬态及接管

- [冷启动与弹窗](release-check/burst.json) 使用新进程启动至宿主响应 WM_NULL，再从打开命令计至弹窗可见且响应 WM_NULL。这次分别为 78 ms、首次 206 ms、热开 65 / 51 / 45 ms。首次运行新二进制的 [截图场次](release-check/ui-True.json) 宿主出现用时 1672 ms，保留该慢样本。原版历史启动只计至首个子进程，缺少同口径可交互时延，无法据此判断相对回退。
- 同一瞬态记录中，启动请求阶段 125 点的 PB/PWS 观测峰值为 3.39 / 2.32 MiB，选中 12/24 过渡阶段 21 点为 62.82 / 45.43 MiB。均为进程总量，离散采样可能漏过更短峰值。快速采集使用 GetProcessMemoryInfo 与 x64 SystemProcessInformation.WorkingSetPrivateSize，打开后与常规采样交叉核对，均为 65859584 / 47616000 字节。按 PID 归属的 GPU 内存单点为专用 0、共享 26.55 MiB，不与 PB 相加。
- [接管记录](release-check/ops.json) · [时钟打开截图](release-check/clock-open.png)。以宿主命令启停接管，向系统时钟矩形中心注入鼠标点击。首次打开可响应，二次启动后仍为同一弹窗、单进程，宿主不可见。再次点击收起。禁用和重新启用后正常退出，两次恢复结果均与启用前的 sShortTime、sTimeFormat、sLongTime、sShortDate、sLongDate 逐项一致。退出使用宿主 Exit 命令。既有托盘人工交互等复核沿用此前记录。

## 复核方式

Windows 原生构建使用 [build-native.cmd](build-native.cmd) 的 MSVC 环境与 Cargo Release。将生成的 EXE 放到上表路径，验证 SHA256。构建缓存和 EXE 留在本机。[采集脚本](scripts/verify-release.ps1) 使用 Windows PowerShell 5.1，按 `ui`、`life`、`matrix`、`burst`、`ops` 顺序分进程执行。脚本沿用本机工作目录，子进程 APPDATA 单独指向证据目录下的 `samples/check-config`，不替换用户日历配置。运行时需退出已有日历，保持桌面可交互。`ops` 会临时接管时钟、修改时间日期格式并点击实际时钟，按正常退出路径恢复。复测会覆盖同名记录。

在仓库根目录执行 `python3 issue5-native-phase2-evidence/scripts/summarize-release.py`，按 [本次原始记录](release-check/) 复算 [RESOURCE-SUMMARY.json](RESOURCE-SUMMARY.json)。每个文件名中的 w 表示天气、d 表示桌面。Windows 采样以字节记录 PB、PWS，以毫秒记录累计 CPU。原始记录中的时间为本机时间（UTC+8）。
