<#
  3-run resource compare: baseline liCalendar vs native PoC.
  Scenarios: tray_idle, desktop_resident.
  Writes samples under evidence root and refreshes SUMMARY.json with corrected desktop gate.
#>
$ErrorActionPreference = 'Stop'
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = if ($env:ISSUE3_EVIDENCE_ROOT) { $env:ISSUE3_EVIDENCE_ROOT } else { Split-Path -Parent $scriptDir }
$repoEvidence = Join-Path (Split-Path -Parent $root) 'li-calendar\issue3-native-poc-evidence'
if (-not (Test-Path $repoEvidence)) { $repoEvidence = Join-Path $scriptDir '..' }
$sample = Join-Path $scriptDir 'sample-tree.ps1'
$configHelper = Join-Path $scriptDir 'write-native-config.ps1'
$baselineExe = 'F:\github\rili\issue1-final-acceptance\builds\baseline\liCalendar.exe'
$nativeExe = Join-Path $root 'builds\li-calendar-native.exe'
$outRoot = Join-Path $root 'samples'
$reuseBaseline = $true

function Stop-Apps {
  Get-Process liCalendar,li-calendar-native -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep 3
}

function Set-BaselineConfig([bool]$Desktop, [bool]$Taskbar) {
  $path = "$env:APPDATA\pro.softsoft.li-calendar\liConfig.json"
  New-Item -ItemType Directory -Force -Path (Split-Path $path) | Out-Null
  if (Test-Path $path) {
    $o = Get-Content $path -Raw | ConvertFrom-Json
  } else {
    $o = [pscustomobject]@{}
  }
  $o | Add-Member -NotePropertyName desktopWidgetEnabled -NotePropertyValue $Desktop -Force
  $o | Add-Member -NotePropertyName taskbarWidgetEnabled -NotePropertyValue $Taskbar -Force
  $o | Add-Member -NotePropertyName customTrayClockEnabled -NotePropertyValue $true -Force
  $json = ($o | ConvertTo-Json -Depth 5)
  [System.IO.File]::WriteAllText($path, $json, (New-Object System.Text.UTF8Encoding $false))
}

function Measure-One([string]$Label, [string]$Exe, [string]$ProcName, [string]$Scenario, [bool]$Desktop, [int]$Run, [int]$SettleSec=15) {
  Stop-Apps
  if ($Label -eq 'native') {
    & $configHelper -Desktop:$Desktop -Taskbar:$false | Out-Null
  } else {
    Set-BaselineConfig -Desktop:$Desktop -Taskbar:$false
  }
  $p = Start-Process $Exe -PassThru
  Start-Sleep -Seconds $SettleSec
  $dir = Join-Path $outRoot "$Label\run$Run"
  New-Item -ItemType Directory -Force -Path $dir | Out-Null
  $out = Join-Path $dir "$Scenario.jsonl"
  if (Test-Path $out) { Remove-Item $out }
  & $sample -ProcessName $ProcName -Label $Label -Scenario $Scenario -OutJsonl $out -Samples 6 -IntervalMs 800 -RootPid $p.Id
  $kids = Get-CimInstance Win32_Process | Where-Object { $_.ParentProcessId -eq $p.Id } | Select-Object ProcessId,Name
  $kids | ConvertTo-Json | Set-Content (Join-Path $dir "$Scenario-children.json") -Encoding utf8
  Stop-Apps
}

function Mean-Jsonl([string]$path, [string]$field) {
  if (-not (Test-Path $path)) { return $null }
  $vals = @(Get-Content $path | ForEach-Object { [double]($_ | ConvertFrom-Json).$field })
  if ($vals.Count -eq 0) { return $null }
  ($vals | Measure-Object -Average).Average
}

Write-Host "=== Phase1 3-run measure (native always; baseline reuse=$reuseBaseline) ==="
for ($run=1; $run -le 3; $run++) {
  $baseTray = Join-Path $outRoot "baseline\run$run\tray_idle.jsonl"
  $baseDesk = Join-Path $outRoot "baseline\run$run\desktop_resident.jsonl"
  if (-not ($reuseBaseline -and (Test-Path $baseTray) -and (Test-Path $baseDesk))) {
    Write-Host "RUN $run baseline tray"
    Measure-One baseline $baselineExe liCalendar tray_idle $false $run 18
    Write-Host "RUN $run baseline desktop"
    Measure-One baseline $baselineExe liCalendar desktop_resident $true $run 18
  } else {
    Write-Host "RUN $run baseline reused from existing samples"
  }
  Write-Host "RUN $run native tray"
  Measure-One native $nativeExe 'li-calendar-native' tray_idle $false $run 12
  Write-Host "RUN $run native desktop"
  Measure-One native $nativeExe 'li-calendar-native' desktop_resident $true $run 12
}

# Build SUMMARY with discarded BOM desktop marked invalid.
$runs = @()
$trayPbB=@(); $trayPbN=@(); $trayPwsB=@(); $trayPwsN=@()
$deskPbB=@(); $deskPbN=@(); $deskPwsB=@(); $deskPwsN=@()
foreach ($run in 1..3) {
  $row = [ordered]@{ run=$run }
  foreach ($pair in @(
    @{k='baseline_tray_idle'; p=(Join-Path $outRoot "baseline\run$run\tray_idle.jsonl")},
    @{k='baseline_desktop_resident'; p=(Join-Path $outRoot "baseline\run$run\desktop_resident.jsonl")},
    @{k='native_tray_idle'; p=(Join-Path $outRoot "native\run$run\tray_idle.jsonl")},
    @{k='native_desktop_resident'; p=(Join-Path $outRoot "native\run$run\desktop_resident.jsonl")}
  )) {
    $pb = Mean-Jsonl $pair.p 'sumPrivateBytes'
    $pws = Mean-Jsonl $pair.p 'sumPrivateWorkingSetBytes'
    $pc = Mean-Jsonl $pair.p 'processCount'
    $row[$pair.k] = [ordered]@{
      privateBytesMB = if ($null -ne $pb) { [math]::Round($pb/1MB, 2) } else { $null }
      privateWSMB = if ($null -ne $pws) { [math]::Round($pws/1MB, 2) } else { $null }
      processCount = $pc
      n = 6
      pwsSources = 'wmi_WorkingSetPrivate'
      authoritative = $true
    }
  }
  # Mark first-pass BOM desktop samples invalid if present under discarded/
  $discard = Join-Path $outRoot "native\run$run\desktop_resident.bom-discarded.jsonl"
  if (Test-Path $discard) {
    $row['native_desktop_resident_bom_discarded'] = [ordered]@{
      note = 'UTF-8 BOM config failed serde; desktop never painted; not used for gate'
      authoritative = $false
      privateBytesMB = [math]::Round((Mean-Jsonl $discard 'sumPrivateBytes')/1MB, 2)
    }
  }
  $runs += $row
  $trayPbB += $row.baseline_tray_idle.privateBytesMB
  $trayPbN += $row.native_tray_idle.privateBytesMB
  $trayPwsB += $row.baseline_tray_idle.privateWSMB
  $trayPwsN += $row.native_tray_idle.privateWSMB
  $deskPbB += $row.baseline_desktop_resident.privateBytesMB
  $deskPbN += $row.native_desktop_resident.privateBytesMB
  $deskPwsB += $row.baseline_desktop_resident.privateWSMB
  $deskPwsN += $row.native_desktop_resident.privateWSMB
}

function Avg($a) { ($a | Measure-Object -Average).Average }
$agg = [ordered]@{
  baseline_tray_pb = (Avg $trayPbB)
  native_tray_pb = (Avg $trayPbN)
  baseline_desk_pb = (Avg $deskPbB)
  native_desk_pb = (Avg $deskPbN)
  baseline_tray_pws = (Avg $trayPwsB)
  native_tray_pws = (Avg $trayPwsN)
  baseline_desk_pws = (Avg $deskPwsB)
  native_desk_pws = (Avg $deskPwsN)
}
$agg.tray_pb_drop_pct = 100.0 * (1.0 - $agg.native_tray_pb / $agg.baseline_tray_pb)
$agg.tray_pws_drop_pct = 100.0 * (1.0 - $agg.native_tray_pws / $agg.baseline_tray_pws)
$agg.desk_pb_drop_pct = 100.0 * (1.0 - $agg.native_desk_pb / $agg.baseline_desk_pb)
$agg.desk_pws_drop_pct = 100.0 * (1.0 - $agg.native_desk_pws / $agg.baseline_desk_pws)
$agg.notes = 'native_desktop_resident uses BOM-free config + painted D2D; bom-discarded samples are non-authoritative'

$summary = [ordered]@{
  generatedAt = (Get-Date).ToString('o')
  headNote = 'Authoritative desktop = painted D2D samples; discarded BOM samples excluded from aggregate'
  runs = $runs
  aggregate = $agg
}
$summaryPath = Join-Path $outRoot 'SUMMARY.json'
($summary | ConvertTo-Json -Depth 8) | ForEach-Object {
  [System.IO.File]::WriteAllText($summaryPath, $_, (New-Object System.Text.UTF8Encoding $false))
}
if (Test-Path $repoEvidence) {
  Copy-Item $summaryPath (Join-Path $repoEvidence 'SUMMARY.json') -Force -ErrorAction SilentlyContinue
}
Write-Host "DONE measure -> $summaryPath"
$agg | ConvertTo-Json
