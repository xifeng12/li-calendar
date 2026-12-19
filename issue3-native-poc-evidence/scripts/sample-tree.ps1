param(
  [Parameter(Mandatory)][string]$ProcessName, # e.g. liCalendar or li-calendar-native
  [Parameter(Mandatory)][string]$Label,
  [Parameter(Mandatory)][string]$Scenario,
  [Parameter(Mandatory)][string]$OutJsonl,
  [int]$Samples = 5,
  [int]$IntervalMs = 1000,
  [int]$RootPid = 0
)

Add-Type @"
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
public static class MemX {
  [StructLayout(LayoutKind.Sequential)]
  public struct PROCESS_MEMORY_COUNTERS_EX {
    public uint cb; public uint PageFaultCount;
    public UIntPtr PeakWorkingSetSize; public UIntPtr WorkingSetSize;
    public UIntPtr QuotaPeakPagedPoolUsage; public UIntPtr QuotaPagedPoolUsage;
    public UIntPtr QuotaPeakNonPagedPoolUsage; public UIntPtr QuotaNonPagedPoolUsage;
    public UIntPtr PagefileUsage; public UIntPtr PeakPagefileUsage; public UIntPtr PrivateUsage;
  }
  [DllImport("psapi.dll", SetLastError=true)]
  static extern bool GetProcessMemoryInfo(IntPtr hProcess, out PROCESS_MEMORY_COUNTERS_EX counters, uint size);
  public static bool TryGet(int pid, out ulong ws, out ulong priv) {
    ws=0; priv=0;
    try {
      var p=Process.GetProcessById(pid);
      var c=new PROCESS_MEMORY_COUNTERS_EX();
      c.cb=(uint)Marshal.SizeOf(typeof(PROCESS_MEMORY_COUNTERS_EX));
      if(!GetProcessMemoryInfo(p.Handle,out c,c.cb)) return false;
      ws=(ulong)c.WorkingSetSize; priv=(ulong)c.PrivateUsage; return true;
    } catch { return false; }
  }
}
"@

function Get-Tree([int]$Root) {
  $all = @(Get-CimInstance Win32_Process)
  $byParent = @{}
  foreach ($p in $all) {
    $k = [string]$p.ParentProcessId
    if (-not $byParent.ContainsKey($k)) { $byParent[$k] = New-Object System.Collections.ArrayList }
    [void]$byParent[$k].Add([int]$p.ProcessId)
  }
  $out = New-Object System.Collections.ArrayList
  $q = New-Object System.Collections.Queue
  $seen = @{}
  $q.Enqueue($Root)
  while ($q.Count -gt 0) {
    $id = [int]$q.Dequeue()
    if ($seen.ContainsKey($id)) { continue }
    $seen[$id] = $true
    [void]$out.Add($id)
    if ($byParent.ContainsKey("$id")) { foreach ($c in $byParent["$id"]) { $q.Enqueue([int]$c) } }
  }
  return @($out)
}

function Get-PrivateWSMap {
  # WMI perf class: WorkingSetPrivate is Private Working Set
  $map = @{}
  try {
    Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -ErrorAction Stop | ForEach-Object {
      if ($_.IDProcess -gt 0) {
        $map[[int]$_.IDProcess] = [int64]$_.WorkingSetPrivate
      }
    }
  } catch {}
  return $map
}

if ($RootPid -le 0) {
  $proc = Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $proc) { throw "process $ProcessName not found" }
  $RootPid = $proc.Id
}

$dir = Split-Path $OutJsonl -Parent
if ($dir) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }

for ($i=0; $i -lt $Samples; $i++) {
  $ids = Get-Tree $RootPid
  $pwsMap = Get-PrivateWSMap
  $procs = @()
  $sumPriv=0L; $sumPws=0L; $sumWs=0L
  foreach ($id in $ids) {
    try { $p = Get-Process -Id $id -ErrorAction Stop } catch { continue }
    $ws = [uint64]0; $priv = [uint64]0
    [void][MemX]::TryGet($id, [ref]$ws, [ref]$priv)
    if ($ws -eq 0) { $ws = [uint64]$p.WorkingSet64 }
    if ($priv -eq 0) { $priv = [uint64]$p.PrivateMemorySize64 }
    $pwsSource = 'wmi_WorkingSetPrivate'
    if ($pwsMap.ContainsKey([int]$id)) {
      $pws = [int64]$pwsMap[[int]$id]
    } else {
      $pws = [int64]$priv
      $pwsSource = 'fallback_privateBytes'
    }
    $sumWs += [int64]$ws; $sumPriv += [int64]$priv; $sumPws += [int64]$pws
    $procs += [ordered]@{ pid=$id; name=$p.ProcessName; workingSetBytes=[int64]$ws; privateBytes=[int64]$priv; privateWorkingSetBytes=[int64]$pws; privateWorkingSetSource=$pwsSource }
  }
  $row = [ordered]@{
    label=$Label; scenario=$Scenario; sampleIndex=$i; ts=(Get-Date).ToString('o'); rootPid=$RootPid
    processCount=$procs.Count; sumWorkingSetBytes=$sumWs; sumPrivateBytes=$sumPriv; sumPrivateWorkingSetBytes=$sumPws; processes=$procs
  }
  ($row | ConvertTo-Json -Compress -Depth 6) | Add-Content $OutJsonl -Encoding UTF8
  if ($i -lt $Samples-1) { Start-Sleep -Milliseconds $IntervalMs }
}
Write-Output "ok $OutJsonl root=$RootPid"
