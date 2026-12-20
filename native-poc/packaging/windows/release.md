### Windows x64 安装

下载附件中以 `-windows-x64-setup.exe` 结尾的安装程序。安装前请从托盘退出旧版或便携版，避免同一时刻有两个版本接管时钟。

- 安装到当前用户目录，无需管理员权限。安装后从开始菜单打开「松鼠日历 Native」，通过托盘图标进入月历。右键托盘图标可启用任务栏时钟接管和桌面日历。
- 此版本使用 Rust、Win32 和 Direct2D。支持农历、节气、休班、宜忌、同日多事件及短过渡。天气可在设置里开启并选择城市。
- 卸载前请从托盘正常退出，再从 Windows「已安装的应用」卸载。个人配置保留在 `%APPDATA%\li-calendar-native`，退出后可重新使用原版。
- 安装程序未进行代码签名。可在 PowerShell 中用 `Get-FileHash .\LiCalendar-Native-0.1.0-windows-x64-setup.exe -Algorithm SHA256` 与同名 `.sha256` 附件核对。

天气数据来自 [Open-Meteo](https://open-meteo.com/)，以图标和取整气温展示，遵循 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)。免费天气接口限非商业用途。区县数据来源及许可随安装程序附带。
