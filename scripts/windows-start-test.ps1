# Proves that the window of ferris-idea.exe opens on Windows (ADR-0036 rule 3.9, phase W4): starts
# the program as a double click does, waits for a visible window titled "Ferris IDEA", takes its
# picture from the screen, checks that something is painted in it, closes it as a user would and
# waits for the program to end.
#
#   windows-start-test.ps1 -Exe ferris-idea.exe -Out DIR [-Seconds 90]
#
# First run 2026-12-25, in a Windows 11 virtual machine on Arm that translates x64.
#
# The picture stays in DIR as windows-start.png, also when the test fails. The settings of the run
# are in a throwaway folder.
param(
  [Parameter(Mandatory = $true)][string]$Exe,
  [Parameter(Mandatory = $true)][string]$Out,
  [int]$Seconds = 90
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0
$Exe = (Resolve-Path $Exe).Path
$settings = Join-Path ([IO.Path]::GetTempPath()) "ferris-idea-start-$PID"
New-Item -ItemType Directory $settings | Out-Null
$env:FERRIS_IDEA_CONFIG_DIR = $settings
$env:FERRIS_IDEA_NO_TAKEOVER = '1'

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class StartTestWindow {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int L, T, R, B; }
  delegate bool Each(IntPtr window, IntPtr data);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  static extern int GetWindowText(IntPtr window, StringBuilder text, int max);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int w, int h, uint flags);
  // Above every other window without moving it, so that the picture shows this one.
  public static bool OnTop(IntPtr window) { return SetWindowPos(window, new IntPtr(-1), 0, 0, 0, 0, 0x0001 | 0x0002); }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
  // The visible window of the process whose title names Ferris IDEA, or zero.
  public static IntPtr Of(uint process) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((window, _) => {
      uint pid; GetWindowThreadProcessId(window, out pid);
      if (pid != process || !IsWindowVisible(window)) return true;
      var title = new StringBuilder(512);
      GetWindowText(window, title, title.Capacity);
      if (!title.ToString().Contains("Ferris IDEA")) return true;
      found = window; return false;
    }, IntPtr.Zero);
    return found;
  }
}
'@
[StartTestWindow]::SetProcessDPIAware() | Out-Null

# The processes started from exactly this file.
function Ours { @(Get-Process ferris-idea -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Exe }) }
function Finish([int]$code, [string]$what) {
  Ours | Stop-Process -Force -ErrorAction SilentlyContinue
  Remove-Item -Recurse -Force $settings -ErrorAction SilentlyContinue
  Write-Host $what
  exit $code
}

if (Ours) { Write-Host "error: $Exe already runs"; exit 1 }
Start-Process -FilePath $Exe
$until = (Get-Date).AddSeconds($Seconds)
$window = [IntPtr]::Zero
while ($window -eq [IntPtr]::Zero -and (Get-Date) -lt $until) {
  Start-Sleep -Milliseconds 500
  foreach ($p in (Ours)) {
    $window = [StartTestWindow]::Of([uint32]$p.Id)
    if ($window -ne [IntPtr]::Zero) {
      $process = $p
      $null = $p.Handle # keeps the exit code readable after the end
      break
    }
  }
}
if ($window -eq [IntPtr]::Zero) { Finish 1 "error: no window within $Seconds s; running: $((Ours).Count)" }

# Painted: the middle of the window shows several colours, twice in a row. A window that never draws is
# one colour. The window is looked up each time: a splash window is gone after a moment.
$colours = 0
$painted = 0
$rect = New-Object StartTestWindow+Rect
while ((Get-Date) -lt $until) {
  Start-Sleep -Seconds 1
  if ($process.HasExited) { Finish 1 "error: the program ended with $($process.ExitCode) after its window opened" }
  $window = [StartTestWindow]::Of([uint32]$process.Id)
  if ($window -eq [IntPtr]::Zero) { $painted = 0; continue }
  [StartTestWindow]::OnTop($window) | Out-Null
  [StartTestWindow]::SetForegroundWindow($window) | Out-Null
  Start-Sleep -Seconds 1
  [StartTestWindow]::GetWindowRect($window, [ref]$rect) | Out-Null
  $w = $rect.R - $rect.L; $h = $rect.B - $rect.T
  if ($w -lt 200 -or $h -lt 150) { continue }
  $picture = New-Object Drawing.Bitmap $w, $h
  $graphics = [Drawing.Graphics]::FromImage($picture)
  $graphics.CopyFromScreen($rect.L, $rect.T, 0, 0, $picture.Size)
  $graphics.Dispose()
  $picture.Save((Join-Path $Out 'windows-start.png'), [Drawing.Imaging.ImageFormat]::Png)
  $seen = @{}
  for ($y = [int]($h * 0.1); $y -lt $h * 0.9; $y += 3) {
    for ($x = [int]($w * 0.1); $x -lt $w * 0.9; $x += 3) { $seen[$picture.GetPixel($x, $y).ToArgb()] = $true }
  }
  $picture.Dispose()
  $colours = $seen.Count
  $painted = if ($colours -ge 16) { $painted + 1 } else { 0 }
  if ($painted -ge 2) { break }
}
if ($painted -lt 2) { Finish 1 "error: the window shows $colours colours; nothing is painted in it" }

$WM_CLOSE = 0x0010
[StartTestWindow]::PostMessage($window, $WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
if (-not $process.WaitForExit(30000)) { Finish 1 'error: the program did not end within 30 s of closing its window' }
Finish 0 "the window opened ($w x $h, $colours colours) and closed"
