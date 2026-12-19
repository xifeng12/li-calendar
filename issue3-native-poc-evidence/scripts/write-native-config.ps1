param(
  [bool]$Desktop = $false,
  [bool]$Taskbar = $false,
  [int]$DesktopX = 120,
  [int]$DesktopY = 120
)

$dir = Join-Path $env:APPDATA 'li-calendar-native'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$path = Join-Path $dir 'config.json'
$obj = [ordered]@{
  desktop_enabled = $Desktop
  taskbar_enabled = $Taskbar
  desktop_x = $DesktopX
  desktop_y = $DesktopY
}
# UTF-8 without BOM (PowerShell 5 Set-Content -Encoding UTF8 writes BOM).
$json = ($obj | ConvertTo-Json -Compress)
[System.IO.File]::WriteAllText($path, $json, (New-Object System.Text.UTF8Encoding $false))
Write-Output $path
