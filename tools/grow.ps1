# Does Dockt keep what it opens? Each thing is opened and closed many times, first one kind alone, then all in turn. What
# is made once and kept is no leak: the memory must level off, so the last rounds may add next to nothing.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern int GetGuiResources(IntPtr p, int kind);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
}
"@
function Key($k, $up) { [L]::keybd_event($k, 0, $(if ($up) { 2 } else { 0 }), [UIntPtr]::Zero) }
function Tap($k) { Key $k; Key $k $true }
function Panel { Key 0x5B; Tap 0x41; Key 0x5B $true; Start-Sleep -Milliseconds 400; Tap 0x1B; Start-Sleep -Milliseconds 300 }
function Begin { Tap 0x5B; Start-Sleep -Milliseconds 400; Tap 0x1B; Start-Sleep -Milliseconds 300 }
function Tab { Key 0x12; Tap 0x09; Start-Sleep -Milliseconds 350; Tap 0x1B; Key 0x12 $true; Start-Sleep -Milliseconds 300 }
function Hover { [L]::SetCursorPos($wide / 2, 8) | Out-Null; Start-Sleep -Milliseconds 700; [L]::SetCursorPos(40, 600) | Out-Null; Start-Sleep -Milliseconds 700 }
function Now { $p = Get-Process Dockt | Sort-Object PrivateMemorySize64 | Select-Object -Last 1; $p.Refresh(); [pscustomobject]@{ mb = [Math]::Round($p.PrivateMemorySize64 / 1MB, 1); at = "$([Math]::Round($p.PrivateMemorySize64 / 1MB, 1)) ($($p.HandleCount) h, $([L]::GetGuiResources($p.Handle, 0)) g, $([L]::GetGuiResources($p.Handle, 1)) u, $($p.Threads.Count) t)" } }
Add-Type -AssemblyName System.Windows.Forms; $wide = [Windows.Forms.Screen]::PrimaryScreen.Bounds.Width; $fails = 0; $env:DOCKT_QUIET = "1"
Start-Process notepad; Start-Process notepad; Start-Sleep 3
foreach ($look in "Liquid Glass", "Windows", "Frosted") {
  $env:DOCKT_FOLDER = "$PWD\grow-$($look -replace ' ')"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=$look`r`ndock=1`r`ntile_used=1`r`ncursors=0`r`n"); Start-Process $Exe; Start-Sleep 12; [L]::SetCursorPos(40, 600) | Out-Null
  "$look, just started: $((Now).at)"
  foreach ($kind in "Panel", "Begin", "Tab", "Hover") {
    $line = @(); foreach ($n in 1..50) { & $kind; if ($n % 10 -eq 0) { $line += (Now).at } }; "$look, ${kind} fifty times: $($line -join ' | ')"
  }
  $all = @((Now).mb); foreach ($n in 1..90) { Panel; Begin; Tab; if ($n % 15 -eq 0) { $all += (Now).mb } }
  $line = "$look, all three 90 times more: $($all -join ' ')"
  # Of six samples the last three against the first three, on average: a leak shows there, a cache that comes and goes does not.
  $early = ($all[1..3] | Measure-Object -Average).Average; $late = ($all[4..6] | Measure-Object -Average).Average
  if ($late - $early -lt 3) { "ok      $line" } else { "FAILED  $line"; $fails++ }
  Start-Sleep 40; "$look, after 40 seconds of rest: $((Now).at)"
  [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 5; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2
}
"$fails failed"; exit $fails
