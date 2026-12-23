### Windows x64 安装

下载附件中以 `-windows-x64-setup.exe` 结尾的安装程序。安装前请从托盘退出旧版或便携版，避免同一时刻有两个版本接管时钟。

- 首次安装可选择当前用户可写的目录，无需管理员权限。升级沿用原位置，换目录前请先卸载旧版。安装后从开始菜单打开「松鼠日历 Native」，通过托盘图标进入月历。右键托盘图标可开启桌面日历，按住组件拖动即可调整位置，无需接管时钟。
- 此版本使用 Rust、Win32 和 Direct2D。支持农历、节气、休班、宜忌、同日多事件及短过渡。天气可在设置里开启并选择城市。
- 卸载前请从托盘正常退出，再从 Windows「已安装的应用」卸载。个人配置保留在 `%APPDATA%\li-calendar-native`，退出后可重新使用原版。
- 安装程序未进行代码签名。可在 PowerShell 中用 `Get-FileHash .\LiCalendar-Native-0.1.1-windows-x64-setup.exe -Algorithm SHA256` 与同名 `.sha256` 附件核对。

天气数据来自 [Open-Meteo](https://open-meteo.com/)，以图标和取整气温展示，遵循 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)。免费天气接口限非商业用途。区县数据来源及许可随安装程序附带。

### 交付与附件核对

留存完成安装验证和用户试用的同一份 Setup、校验文件和 `candidate.json`。获准创建 Release 后，先复算 Setup 与同名校验文件所列 SHA256，再将现有文件上传到指向候选完整源码 SHA 的 `native-v0.1.1` 草稿。

```powershell
$candidate = Get-Content .\candidate.json -Raw | ConvertFrom-Json
$setup = $candidate.setup
if ((Get-FileHash -LiteralPath $setup).Hash -ne $candidate.setup_sha256) { throw 'Setup SHA256 mismatch' }
gh release create native-v0.1.1 $setup "$setup.sha256" --repo xifeng12/li-calendar --draft --target $candidate.source --title "松鼠日历 Native v0.1.1"
if ($LASTEXITCODE) { throw 'Draft upload failed' }
$readback = New-Item -ItemType Directory (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid()))
gh release download native-v0.1.1 --repo xifeng12/li-calendar --pattern "$setup*" --dir $readback.FullName
if ($LASTEXITCODE -or (Get-FileHash -LiteralPath (Join-Path $readback $setup)).Hash -ne $candidate.setup_sha256 -or
    (Get-FileHash -LiteralPath (Join-Path $readback "$setup.sha256")).Hash -ne (Get-FileHash -LiteralPath "$setup.sha256").Hash) { throw 'Attachment readback mismatch' }
```

将回读 SHA256 写入验收报告。同一候选的后续操作沿用已试用的文件。
