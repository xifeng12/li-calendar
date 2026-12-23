# 松鼠日历 · Windows 原生版 v0.1.1

独立的 Windows x64 程序使用 Win32、Direct2D 和 DirectWrite。应用常驻托盘，月历收起时销毁窗口。支持农历、节假日与调休、宜忌、倒计时、双事件动效、置顶、主题、桌面日历和开机自启。

## 安装、升级和回退

- 核对 `LiCalendar-Native-0.1.1-windows-x64-setup.exe` 的 SHA256 与同名 `.sha256` 后，先从托盘正常退出正在运行的日历，再执行安装程序。从开始菜单打开「松鼠日历 Native」。
- 首次安装时，在「选择安装位置」页点击「浏览」或输入当前账户可写的文件夹。默认位置是 `%LOCALAPPDATA%\Programs\LiCalendarNative`。覆盖升级沿用原目录。要换盘或更换目录，请先正常退出并卸载旧版，再安装到新位置。个人配置会保留。
- 从 v0.1.0 升级前请备份个人配置。预期首次运行会把原来开启的自启项迁移到当前用户的启动文件夹。真实覆盖升级的验证状态见[本轮报告](../issue5-native-phase2-evidence/V0.1.1-ACCEPTANCE.md#field-test)。关闭自启后可从托盘正常退出，再通过 Windows「已安装的应用」卸载。
- 回退至 v0.1.0 时，先关闭自启、正常退出并卸载 v0.1.1，再用已核对哈希的 v0.1.0 安装程序重装。回退至跨平台原版时，卸载后启动原版即可。卸载保留原生配置和待恢复的时钟备份。

## 构建和测试

使用 Rust stable MSVC、Visual Studio C++ Build Tools 和 Windows SDK。在 x64 Native Tools 命令行中进入 native-poc 后执行以下命令。构建图标需要 Windows SDK 的 rc.exe。

```bat
cargo build --locked --release
cargo test --locked --release --lib --bin li-calendar-native
target\release\li-calendar-native.exe
```

交付候选在干净提交上通过 `native-poc/packaging/windows/package.ps1` 或对应的 Windows Actions 工作流生成一次。产物包含安装程序、校验文件和源码与主程序身份记录。安装完成后使用 `candidate.json` 中的 `application_sha256` 核验实际运行程序。交付与附件回读步骤见 [发布说明](packaging/windows/release.md)。

## 使用与恢复

- 点击托盘图标打开月历。齿轮打开设置，铃铛打开 Windows 通知中心。启用时钟接管后可点击任务栏时间或日期切换月历。Explorer 重建任务栏时会重新添加托盘图标。
- 右键托盘图标开启「桌面日历」后，按住桌面组件的标题或任意日期格拖动，松开后保存位置。无需接管系统时钟。带齿轮和置顶按钮的是月历弹窗，空间狭窄时可先将它收起。
- 设置里勾选“接管任务栏时钟点击”后点保存才会切换。取消、Esc 或关闭设置都会放弃草稿。展开列表时，第一次 Esc 只收起列表。托盘菜单中的接管操作立即生效。
- 天气使用 Open-Meteo。搜索或筛选后点选结果，下方会列出待保存地点。更换筛选会清除未保存的选择，关闭天气会保留已保存的地点。详见[区县数据来源](assets/locations-LICENSE.txt)。
- 配置和启动记录 `startup.log` 保存在 `%APPDATA%\li-calendar-native`。设置 `LI_CALENDAR_LIFECYCLE_LOG` 后，程序正常退出时写入指定的生命周期日志。登录启动使用当前用户启动文件夹中的 `LiCalendarNative.lnk`，创建后移除同一安装的旧 Run 项。迁移前请在旧位置关闭自启。启动记录以 `login` 标记 `--autostart` 入口，以 `manual` 标记普通启动。托盘尚未就绪时每 2 秒重试，时钟接管暂时失败时每 30 秒重试。
- 自定义时钟格式会修改当前用户的五项日期时间格式。程序先将原值保存到 `%LOCALAPPDATA%\li-calendar-native\clock-original.json`，禁用或退出时只恢复仍与程序写入值相同的项。使用期间从程序外改过的值保留。异常中断后下一次启动先恢复，再按设置重新启用。若提示恢复失败，请保留备份，检查文件和注册表权限。要长期恢复原格式，请关闭自定义格式或退出程序。
- 无法读取配置时会提示并退出。先复制 `%APPDATA%\li-calendar-native\config.json` 作为备份，再解除占用或修复文件后重开。设置保存失败时保留输入，解除占用后再次保存。若有待恢复的时钟备份，务必先用本版完成恢复再回退。

## 桌面回归

在独立测试账户或可回退的 Windows 桌面中安装候选后，从仓库根目录执行。先退出测试账户中运行的日历。脚本使用单独配置和日志，启用测试模式跳过开机自启同步。登录自启须从真实注销和登录操作独立验证。

```powershell
$install = Get-ItemProperty -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\LiCalendarNative'
$exe = Join-Path $install.InstallLocation 'li-calendar-native.exe'
$manifest = Read-Host 'candidate.json 的绝对路径'
$expected = (Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json).application_sha256
powershell.exe -NoProfile -File .\issue5-native-phase2-evidence\scripts\verify-release.ps1 -Mode day -InstalledExe $exe -ExpectedHash $expected
powershell.exe -NoProfile -File .\issue5-native-phase2-evidence\scripts\check-recovery.ps1 -InstalledExe $exe -ExpectedHash $expected
```

`day` 观察非当前月份的两次真实 Tick，再模拟日期切换。恢复脚本默认验证 Alt+F4 后重开、模拟任务栏重建、日志位置和自启项隔离。在独立账户使用 `-CrashTest -IsolatedWindowsAccount` 可验证异常终止、五项格式恢复、按配置接管及正常退出。此前的 [Issue #5 验收报告](../issue5-native-phase2-evidence/PHASE2-REPORT.md) 保留原版同机基线和验收标准。
