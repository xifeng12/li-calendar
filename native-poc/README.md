# 松鼠日历 · Windows 原生版

独立的 Windows x64 程序使用 Win32、Direct2D 和 DirectWrite。应用常驻托盘，月历收起时销毁窗口。支持农历、节假日与调休、宜忌、倒计时、双事件动效、置顶、主题、桌面日历和开机自启。

## 构建和测试

使用 Rust stable MSVC、Visual Studio C++ Build Tools 和 Windows SDK。在 x64 Native Tools 命令行中进入 native-poc 后执行以下命令。构建图标需要 Windows SDK 的 rc.exe。

```bat
cargo build --locked --release
cargo test --locked --release --lib --bin li-calendar-native
target\release\li-calendar-native.exe
```

也可从仓库根目录运行 [构建脚本](../issue5-native-phase2-evidence/build-native.cmd)，产物位于脚本旁的 builds 目录。交互回归需要 Windows 桌面，不能以 CI 代替。

## 使用与恢复

- 点击托盘图标打开月历。齿轮打开设置，铃铛打开 Windows 通知中心。启用时钟接管后可点击任务栏时间或日期切换月历。Explorer 重建任务栏时会重新添加托盘图标。
- 天气为可选功能，使用 Open-Meteo。可按省市区县选择或搜索地点，详见[区县数据来源](assets/locations-LICENSE.txt)。
- 配置、启动记录 `startup.log` 和最近一次正常退出时的生命周期日志保存在 `%APPDATA%\li-calendar-native`。登录启动使用当前用户启动文件夹中的 `LiCalendarNative.lnk`，创建后移除旧的同名 Run 项。移动程序后需从新路径手动启动一次。启动记录中 `login` 表示由自启入口启动，`manual` 表示普通启动。托盘尚未就绪时每 2 秒重试，时钟接管暂时失败时每 30 秒重试。
- 自定义时钟格式会修改当前用户的五项日期时间格式。程序先将原值保存到 `%LOCALAPPDATA%\li-calendar-native\clock-original.json`，正常禁用或退出时恢复并核对。异常中断后下一次启动先恢复，再按设置重新启用。若提示恢复失败，请保留备份，检查文件和注册表权限。要长期恢复原格式，请关闭自定义格式或退出程序。
- 回退前先关闭自启并从托盘正常退出，再启动原版，避免同时接管时钟。

## 桌面回归

从仓库根目录在独立的 Windows PowerShell 进程中执行。先退出正在运行的日历。脚本使用单独配置，并设置 LI_CALENDAR_TEST_MODE 跳过开机自启同步。

```powershell
powershell.exe -NoProfile -File .\issue5-native-phase2-evidence\scripts\check-recovery.ps1
```

默认验证 Alt+F4 后重开、模拟任务栏重建、日志位置和自启项隔离。可选的 `-CrashTest` 会临时切换真实系统时钟格式，终止脚本自己的测试实例并重新启动，检查异常恢复和正常退出。测试期间请勿操作日历。此前的 [Issue #5 验收报告](../issue5-native-phase2-evidence/PHASE2-REPORT.md) 对应其中记录的冻结版本。
