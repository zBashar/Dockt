# Tries the Windows key next to the real Kept and Typt: installs both from their public pages, starts Dockt before or
# after them, and presses Windows+E, Windows+S and the Windows key alone, several times over more than a minute
# (each of the three sets its listening to the keyboard anew now and then, so who listens first changes).
param([string]$Exe = ".\Dockt.exe", [string]$Order = "dockt-last", [int]$Rounds = 4)
$ErrorActionPreference = "Continue"
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class K {
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  public static bool Answers(IntPtr h, uint wait) { IntPtr r; return SendMessageTimeoutW(h, 0, IntPtr.Zero, IntPtr.Zero, 0, wait, out r) != IntPtr.Zero; }
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  public static string Name() { uint p; GetWindowThreadProcessId(GetForegroundWindow(), out p); try { return System.Diagnostics.Process.GetProcessById((int)p).ProcessName; } catch { return "nothing"; } }
}
"@
$script:bad = 0
function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:bad++ } }
function Key($k, $up = $false) { [K]::keybd_event($k, 0, $(if ($up) { 2 } else { 0 }), [UIntPtr]::Zero); Start-Sleep -Milliseconds 120 }
function Tap($k) { Key $k; Key $k $true }
function With($k) { Key 0x5B; Tap $k; Key 0x5B $true }
function Finder { [K]::IsWindowVisible([K]::FindWindowW("DocktFind", [NullString]::Value)) }
# Whether the search shows, looked at ten times a second for two seconds: 1 shows, 0 does not.
function Seen { $out = ""; foreach ($n in 1..20) { $out += [int](Finder); Start-Sleep -Milliseconds 100 }; $out }
function Front { [K]::Name() }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
# The whole screen at half size into the log, as text: SHOT <name> <base64 jpeg>.
function Picture($name) {
  $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $b = New-Object Drawing.Bitmap $s.Width, $s.Height
  $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose()
  $h = New-Object Drawing.Bitmap $b, ([int]($s.Width / 2)), ([int]($s.Height / 2))
  $m = New-Object IO.MemoryStream; $h.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg)
  "SHOT $name " + [Convert]::ToBase64String($m.ToArray())
}
function Others { Get-Process Kept, Typt -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { "$($_.Name)" } }
function Running { Get-CimInstance Win32_Process | Where-Object { $_.Name -match "^(Kept|Typt|Dockt)" } | ForEach-Object { "runs: $($_.Name) $(($_.CommandLine -replace '^"[^"]*"\s*', '') -replace '^\S+\.exe\s*', '')" } }
function Away {
  if (Finder) { Tap 0x1B; Start-Sleep 1 }
  Get-Process Kept, Typt -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { $_.CloseMainWindow() | Out-Null }
  foreach ($n in 1..4) { $e = [K]::FindWindowW("CabinetWClass", [NullString]::Value); if ($e -eq [IntPtr]::Zero) { break }; [K]::PostMessageW($e, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 600 }
  Start-Sleep 1
}
function Dockt {
  $env:DOCKT_KEYS_TEST = "1"; $env:DOCKT_FOLDER = "$PWD\own"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  Start-Process $Exe; foreach ($n in 1..40) { Start-Sleep 1; if ([K]::FindWindowW("DocktFind", [NullString]::Value) -ne [IntPtr]::Zero) { break } }; Start-Sleep 5
  Check ([K]::FindWindowW("DocktFind", [NullString]::Value) -ne [IntPtr]::Zero) "Dockt runs"
}
function Tools {
  foreach ($name in "Kept", "Typt") {
    # Not -Wait: that would also wait for the program the setup starts when it is done.
    $p = Start-Process ".\$name-Setup.exe" -ArgumentList "/quiet", "/default" -PassThru
    $done = $p.WaitForExit(120000)
    "setup of ${name}: ended $done code $($p.ExitCode)"
    Start-Sleep 3
    if (-not (Get-Process $name -ErrorAction SilentlyContinue)) {
      $at = "$env:ProgramFiles\$name\$name.exe"
      if (Test-Path $at) { Start-Process $at; "started $name by hand" } else { "no $at" }
    }
  }
  Start-Sleep 8
  Check ([bool](Get-Process Kept -ErrorAction SilentlyContinue)) "Kept runs"
  Check ([bool](Get-Process Typt -ErrorAction SilentlyContinue)) "Typt runs"
}
if ($Order -eq "dockt-first") { Dockt; Tools } else { Tools; Dockt }
Running
Away
# Kept's very first window takes a fresh machine a while: that is Kept's own start, so it is waited for before anything is judged.
With 0x45; $w = [Diagnostics.Stopwatch]::StartNew(); while ($w.Elapsed.TotalSeconds -lt 90 -and @(Others) -notcontains "Kept") { Start-Sleep 1 }; "Kept's first window after $([int]$w.Elapsed.TotalSeconds) s"
Get-Process Kept -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { $_.CloseMainWindow() | Out-Null }; Start-Sleep 3
# The same for the first picture of the search: this machine has no graphics card, and drawing it with everything just installed
# has taken it up to fifteen seconds. Keys pressed meanwhile are not lost, but they come too late to be judged one by one.
With 0x53; $w = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep 2; $there = [K]::Answers([K]::FindWindowW("DocktFind", [NullString]::Value), 60000); "the search first answers after $([int]$w.Elapsed.TotalMilliseconds) ms: $there"; Away
foreach ($round in 1..$Rounds) {
  "round $round"
  With 0x45; foreach ($n in 1..5) { Start-Sleep 3; if ($n -gt 1 -or $round -gt 1) { if (@(Others) -contains "Kept") { break } } } # its first window takes a slow machine a while
  $f = Finder; $o = @(Others)
  "after Windows+E: search $f, windows of: $($o -join ' ')"
  Check (-not $f) "Windows+E does not open Dockt's search"
  Check ($o -contains "Kept") "Windows+E opens Kept"
  Away
  With 0x53; Start-Sleep 3
  $f = Finder; $o = @(Others)
  "after Windows+S: search $f, windows of: $($o -join ' ')"
  Check $f "Windows+S opens Dockt's search"
  Check (-not ($o -contains "Typt")) "Windows+S does not open Typt"
  Away
  "before the key alone: in front $(Front)"
  Tap 0x5B; $seen = Seen
  "after the key alone: $seen, in front $(Front)"
  Check (Finder) "the Windows key alone opens Dockt's search"
  Tap 0x5B; $seen = Seen
  "after the key again: $seen, in front $(Front)"
  if ($round -le 2) { Picture "again-$round" }
  if ($round -eq 1 -or $script:bad) { Get-Content "$env:DOCKT_FOLDER\keys.txt" -ErrorAction SilentlyContinue | Select-Object -Last 60 | ForEach-Object { "heard: $_" } }
  Check (-not (Finder)) "and pressed again closes it"
  Check ((Front) -notmatch "SearchHost|StartMenuExperienceHost|SearchApp") "and Windows' own Start or search did not come: in front $(Front)"
  if ((Front) -match "SearchHost|StartMenuExperienceHost|SearchApp") { Tap 0x1B; Start-Sleep 1 }
  Away
  if ($round -lt 4) { Start-Sleep 22 }
}
Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 3
Get-Content "$env:DOCKT_FOLDER\stuck.txt" -TotalCount 260 -ErrorAction SilentlyContinue | ForEach-Object { "STUCK $_" }
"$script:bad FAILED"
exit $script:bad
