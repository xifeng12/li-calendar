# Issue #5 · Windows 温度负零修复版资源与生命周期验收

用户于 2026 年 12 月 19 日确认温度修复版试用没有问题，指定沿用这份 Release 重新验收。[复核要求](https://github.com/xifeng12/li-calendar/issues/5#issuecomment-7858463810) 中已接受的架构、P0、日历数据、详情布局和节日动效沿用原结论。[PR #6](https://github.com/xifeng12/li-calendar/pull/6) 保持 Draft，阶段最终结论留给维护者。未合并、未发布。

| 项目 | 标识 |
|---|---|
| 分支 | `codex/issue5-native-calendar-phase2` |
| 源码 | [7aed055](https://github.com/xifeng12/li-calendar/commit/7aed0551d2f078c4e317c8c661b49d65b7e84bda) · 第一阶段冻结 `639efd4` · 原版 `c742501` |
| 本地 Release | `F:\github\rili\issue5-native-phase2-evidence\builds\li-calendar-native.exe` |
| SHA256 | `D73A621877C9099D1A5FC0127F6E5876B694D4B84E0D0D4BCDC9FC8BFA85FC7B` |
| 入口 | [试用记录](USER-TEST.md) · [校验值](EXE-SHA256.txt) · [汇总](RESOURCE-SUMMARY.json) · [原始记录](release-check/) |

## 试用与回归范围

本次源码相对上一轮仅改动 [温度显示和回归测试](../native-poc/src/ui/paint.rs)。沿用原有取整规则，将最高温或最低温取整后出现的负零统一显示为 0°。Release 单元测试覆盖负零、小负数、普通负温与正温。[试用时的北京预报](release-check/zero-trial.png) 显示 0° / -7°。试用程序、构建目录和交付路径的三个文件哈希一致，未重新构建。

- **通知**　[上一版的通知入口](history/320A71FD/notifications.png) 与 [上轮报告](https://github.com/xifeng12/li-calendar/blob/781073b225418912aa06f7ac21dd3402ee299fbd/issue5-native-phase2-evidence/PHASE2-REPORT.md) 仅作历史参考。系统铃铛保持隐藏，未直接点击可见的系统铃铛。本轮对实际任务栏时钟另行回归。
- **天气**　150% 缩放，144 DPI。自动回归使用北京坐标 39.9042、116.4074，[开](release-check/ui-True.json) / [关](release-check/ui-False.json) 分开启动。Open-Meteo 预报覆盖 16 天。可核对 [19 日](release-check/True-20261219.png)、[24 日](release-check/True-20261224.png)、[元旦](release-check/True-20270101.png) 和 [关闭天气](release-check/False-20261224.png)。预报期内无调班日，“班”仅核对与“休”共用的角标代码。
- **沿用证据**　[原功能清单](FEATURE-INVENTORY.md)、[P0](P0-EVIDENCE.md)、oracle 和 [双事件动画](final/UX-RETEST-HASHES.json) 属于此前已接受的验证。未重跑整个架构测试或另做数据差分。旧版 `final/`、`ROUNDS-SUMMARY.json` 不参与本轮统计。

## 三轮独立资源采样

[同机原版进程树](../issue3-native-poc-evidence/SUMMARY.json) 托盘 PB/PWS 为 285.43 / 210.31 MiB，桌面为 290.02 / 202.08 MiB。PB 为 Private Bytes，PWS 为 Private Working Set，分别读取 PrivateMemorySize64 和 WMI WorkingSetPrivate。每组每轮独立启动，稳定后取 6 个点，先求轮均值，再跨轮平均。下表单位为 MiB，顺序均为 PB / PWS。

| 场景与天气 | 第 1 轮 | 第 2 轮 | 第 3 轮 | 均值 | 降幅 |
|---|---|---|---|---|---|
| 托盘关 | 2.91 / 2.12 | 2.85 / 1.98 | 2.99 / 2.10 | 2.92 / 2.07 | 98.98% / 99.02% |
| 托盘开 | 2.89 / 2.25 | 2.84 / 2.19 | 2.89 / 2.30 | 2.87 / 2.25 | 98.99% / 98.93% |
| 桌面关 | 39.58 / 24.41 | 39.62 / 24.62 | 39.65 / 24.59 | 39.62 / 24.54 | 86.34% / 87.86% |
| 桌面开 | 41.18 / 25.89 | 41.20 / 25.92 | 41.20 / 25.86 | 41.19 / 25.89 | 85.80% / 87.19% |

四组八项均超过 50% 门槛，最低降幅 **85.80%**。72 点均无弹窗和子进程，桌面组组件实际可见（[开](release-check/desktop-True.png) / [关](release-check/desktop-False.png)）。六次开启天气的运行均在首个采样点前应用 16 天预报。各轮首尾累计 CPU 时间差均为 0 ms，受计时精度和采样时长限制。

## 开闭与连续隐藏

[正式记录](release-check/life.json) 在开启天气、关闭桌面组件的条件下，通过宿主命令开闭 20 次，按 PID 轮询弹窗。日志逐次记录销毁。第 10 至 20 次打开的两项内存都略降，句柄数从 540 增至 567，隐藏后降至 509。未将短期观察外推为长期无泄漏。

| 时点 | PB / PWS（MiB） | 句柄数 |
|---|---|---|
| 第 1 次打开 | 61.50 / 44.27 | 515 |
| 第 10 次打开 | 63.65 / 47.46 | 540 |
| 第 20 次打开 | 63.35 / 47.16 | 567 |
| 隐藏 0.618 秒 | 41.43 / 37.82 | 514 |
| 隐藏 30.834 秒 | 23.69 / 20.09 | 515 |
| 隐藏 300.869 秒 | 22.76 / 19.57 | 509 |

首次可见 30 ms，后 19 次平均 19.89 ms，销毁平均 30.75 ms。计时到窗口可见或句柄消失，消息响应另测。

11:20:25.236 最后一次隐藏销毁，11:25:26.214 重新创建，11:25:26.277 显示。期间 11 个样本弹窗句柄均为 0，进程累计 CPU 增加 31.25 ms。无新预报应用日志，不能据此统计 HTTP 请求次数。重新打开后正常退出，无残留进程。

## 启动、瞬态和接管

- [启动与瞬态](release-check/burst.json) 从新进程启动至宿主响应 WM_NULL 用时 89 ms。弹窗从命令到可见并响应 WM_NULL，首次 281 ms，热开 75 / 76 / 76 ms。原版历史数据只计至首个子进程，缺少同口径可交互时延，未判定相对回退。
- 天气请求阶段 122 点 PB/PWS 观测峰值 3.46 / 2.36 MiB，12 月 24 日动效阶段 23 点为 63.06 / 45.59 MiB。离散样本为进程总量，可能漏过短峰。快速采样使用 GetProcessMemoryInfo 和 x64 SystemProcessInformation.WorkingSetPrivateSize，打开后和常规口径交叉核对均为 66121728 / 47808512 字节。该 PID 的 GPU 内存单点为专用 0、共享 26.56 MiB，单列。
- [接管日志](release-check/ops.json) · [时钟打开](release-check/clock-open.png)。启用后向时钟矩形中心注入鼠标点击，窗口可响应。第二次启动退出码 0，原弹窗句柄不变，仅一个实例，宿主不可见。再次点击收起。禁用、重新启用并正常退出，禁用和退出后的 sShortTime、sTimeFormat、sLongTime、sShortDate、sLongDate 均与启用前一致。
- 本轮 18 份正式记录均为同一哈希，退出码和残留进程数均为 0。未对已退出的线程或钩子单独枚举。首次 PrintWindow 采集的 24 日天气开启截图为空白帧，原因未确定。用原脚本重采天气开关两组，确认 24 日可见双事件和 -1° / -6°，19 日显示 0° / -7°。正式记录采用重采的 UI 场次，资源和生命周期数据未替换。

## 复核与回退

1. 本次直接使用试用版，未重新构建。复核源码时，可另用 [构建脚本](build-native.cmd) 和 MSVC、Windows SDK、Cargo 生成本地 Release。仓库不包含 EXE 或构建缓存。
2. [采集脚本](scripts/verify-release.ps1) 从仓库同级的 `issue5-native-phase2-evidence/builds` 读取程序，先校验哈希。退出已有日历，保持 Windows 桌面可交互。用 Windows PowerShell 5.1 分进程依次执行 `life`、`matrix`、`burst`、`ui`、`ops`。子进程 APPDATA 指向独立的 `samples/check-config`。最后一项会临时修改时钟格式并向任务栏发送点击。复测会覆盖同名记录。
3. 在仓库根目录运行 `python3 issue5-native-phase2-evidence/scripts/summarize-release.py` 复算汇总。文件名 w 表示天气，d 表示桌面。原始内存以字节记录，CPU 累计值为毫秒，时间为本机 UTC+8。
4. 正常退出原生版后可启动原版。本轮未安装或发布程序，未改动 Windows 通知显示设置。
