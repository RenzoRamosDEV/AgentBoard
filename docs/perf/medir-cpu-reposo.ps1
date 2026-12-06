<#
.SYNOPSIS
  Mide la CPU en reposo del árbol de procesos de AgentBoard (agentboard.exe + todos sus
  descendientes, incluidos los msedgewebview2 de WebView2).

.DESCRIPTION
  Espera -Settle segundos de estabilización, toma el tiempo de CPU acumulado de todos los
  procesos del árbol, espera -Seconds segundos sin interacción y vuelve a tomarlo.
  Resultado: delta de CPU / (segundos x núcleos lógicos), en %.
  Con -Minimize minimiza la ventana principal antes de estabilizar y la restaura al final.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File docs/perf/medir-cpu-reposo.ps1
  powershell -ExecutionPolicy Bypass -File docs/perf/medir-cpu-reposo.ps1 -Minimize
  powershell -ExecutionPolicy Bypass -File docs/perf/medir-cpu-reposo.ps1 -ProcessId 1234
#>
param(
  [int]$ProcessId = 0,
  [int]$Settle = 10,
  [int]$Seconds = 30,
  [switch]$Minimize
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win {
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
}
"@

if ($ProcessId -eq 0) {
  $root = Get-Process agentboard -ErrorAction Stop | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
  if (-not $root) { $root = Get-Process agentboard -ErrorAction Stop | Select-Object -First 1 }
} else {
  $root = Get-Process -Id $ProcessId -ErrorAction Stop
}

function Get-Tree([int]$rootId) {
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
  $ids = New-Object System.Collections.Generic.HashSet[int]
  [void]$ids.Add($rootId)
  do {
    $added = 0
    foreach ($p in $all) {
      if ($ids.Contains([int]$p.ParentProcessId) -and $ids.Add([int]$p.ProcessId)) { $added++ }
    }
  } while ($added -gt 0)
  return $ids
}

function Get-CpuMs($ids) {
  $total = 0.0
  foreach ($id in $ids) {
    $p = Get-Process -Id $id -ErrorAction SilentlyContinue
    if ($p) { $total += $p.TotalProcessorTime.TotalMilliseconds }
  }
  return $total
}

$hwnd = $root.MainWindowHandle
if ($Minimize) { [void][Win]::ShowWindow($hwnd, 6) }        # SW_MINIMIZE
else { [void][Win]::ShowWindow($hwnd, 9); [void][Win]::SetForegroundWindow($hwnd) }  # SW_RESTORE

Start-Sleep -Seconds $Settle
$ids = Get-Tree $root.Id
$cpu0 = Get-CpuMs $ids
$t0 = [Diagnostics.Stopwatch]::StartNew()
Start-Sleep -Seconds $Seconds
$cpu1 = Get-CpuMs $ids
$elapsed = $t0.Elapsed.TotalMilliseconds

$cores = [Environment]::ProcessorCount
$pct = ($cpu1 - $cpu0) / ($elapsed * $cores) * 100
$ram = 0
foreach ($id in $ids) { $p = Get-Process -Id $id -ErrorAction SilentlyContinue; if ($p) { $ram += $p.PrivateMemorySize64 } }

if ($Minimize) { [void][Win]::ShowWindow($hwnd, 9) }

[pscustomobject]@{
  Modo       = $(if ($Minimize) { "minimizada" } else { "primer plano" })
  Procesos   = $ids.Count
  CpuMs      = [math]::Round($cpu1 - $cpu0, 0)
  Segundos   = [math]::Round($elapsed / 1000, 1)
  Nucleos    = $cores
  CpuPct     = [math]::Round($pct, 2)
  RamPrivMB  = [math]::Round($ram / 1MB, 0)
}
