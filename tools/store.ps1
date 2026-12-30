# A press on a kept program in the dock opens it: one from the Store, also after an update moved its folder, one that runs
# already but shows no window, and an ordinary one. One that never shows a window stops hopping after five seconds.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class M {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
}
"@
[M]::SetProcessDPIAware() | Out-Null; $nul = [NullString]::Value; $none = [IntPtr]::Zero; $script:fails = 0
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
(New-Object -ComObject Shell.Application).MinimizeAll()
$csc = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
[IO.File]::WriteAllText("$PWD\hider.cs", @'
using System; using System.Drawing; using System.Threading; using System.Windows.Forms;
static class P {
  // Runs once, without a window; started again it says nothing. Only its sign by the clock opens its window.
  [STAThread] static void Main() { bool first; var m = new Mutex(true, "DocktStoreCheck", out first); if (!first) return;
    var f = new Form { Text = "Out of hiding", BackColor = Color.SeaGreen, Bounds = new Rectangle(500, 300, 500, 400), StartPosition = FormStartPosition.Manual };
    f.FormClosing += (s, e) => { e.Cancel = true; f.Hide(); }; var h = f.Handle;
    var i = new NotifyIcon { Icon = SystemIcons.Shield, Text = "Hider", Visible = true }; i.MouseClick += (s, e) => { f.Show(); f.Activate(); }; Application.Run(); GC.KeepAlive(m); }
}
'@); & $csc /nologo /target:winexe "/out:$PWD\Hider.exe" /r:System.Windows.Forms.dll /r:System.Drawing.dll "$PWD\hider.cs"
[IO.File]::WriteAllText("$PWD\silent.cs", "static class P { static void Main() { } }"); & $csc /nologo /target:winexe "/out:$PWD\Silent.exe" "$PWD\silent.cs"
# WhatsApp itself, if this machine can have it.
try { $w = Start-Process winget "install", "--id", "9NKSQGP7F2NH", "--source", "msstore", "--accept-package-agreements", "--accept-source-agreements", "--silent" -PassThru -NoNewWindow; if (-not $w.WaitForExit(240000)) { $w.Kill() }; "winget ended with $($w.ExitCode)" } catch { "no winget: $_" }
$pins = @(); $kinds = [ordered]@{}
foreach ($p in Get-AppxPackage | Where-Object { $_.InstallLocation -like "*\WindowsApps\*" -and -not $_.IsFramework }) {
  $list = "$($p.InstallLocation)\AppxManifest.xml"; if (-not (Test-Path $list)) { continue }; $a = @(([xml](Get-Content $list)).Package.Applications.Application)[0]; if (-not $a.Executable) { continue }
  "store: $($p.Name) $($p.Version) $($a.Executable)"
  if ($p.Name -notmatch "WhatsApp|FeedbackHub|WindowsNotepad|Paint|Calculator|Photos") { continue }
  $file = "$($p.InstallLocation)\$($a.Executable)"; $kinds[$p.Name] = $file
}
$cmd = "$env:WINDIR\System32\charmap.exe"; $kinds["Ordinary"] = $cmd; $kinds["Hider"] = "$PWD\Hider.exe"; $kinds["Silent"] = "$PWD\Silent.exe"
Start-Process "$PWD\Hider.exe"
function Check($good, $words) { if ($good) { "ok      $words" } elseif ($script:which -eq "before") { "        so it was: $words" } else { "FAILED  $words"; $script:fails++ } }
function State { $f = "$env:DOCKT_FOLDER\dock.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [M]::PostMessageW([M]::FindWindowW("DocktDock", $nul), 0x8047, $none, $none) | Out-Null; Start-Sleep -Milliseconds 400; Get-Content $f -ErrorAction SilentlyContinue }
function Say($name) { $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $shot = New-Object Drawing.Bitmap $s.Width, $s.Height; $g = [Drawing.Graphics]::FromImage($shot); $g.CopyFromScreen(0, 0, 0, 0, $shot.Size); $m = New-Object IO.MemoryStream; $shot.Save($m, $jpeg, $null); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace '(..)', '$1.') }
foreach ($script:which in "before", "now") {
  $file = if ($which -eq "before") { $Old } else { $Exe }; if (-not $file) { continue }
  foreach ($moved in $false, $true) {
    $env:DOCKT_FOLDER = "$PWD\store-$which-$moved"; $env:KASHKOOL_STYLE = "$PWD\store-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
    # After an update the pin still names the folder of the version before.
    $text = ($kinds.Keys | ForEach-Object { $f = $kinds[$_]; if ($moved) { $f = $f -replace '(\\WindowsApps\\[^_]+_)[^_]+_', '${1}0.0.0.1_' }; "$($f.ToLower())`t$_`t$f`r`n" }) -join ""
    [IO.File]::WriteAllText("$env:DOCKT_FOLDER\pins.txt", $text); [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ncursors=0`r`n"); [M]::SetCursorPos(900, 400) | Out-Null; Start-Process $file; Start-Sleep 9; Say "$which-$moved"
    foreach ($name in $kinds.Keys) {
      if ($moved -and $kinds[$name] -notlike "*WindowsApps*") { continue }
      $line = State | Where-Object { $_ -match "^item (-?\d+) (-?\d+) Task\(\d+\) \d+ (.*)$" -and ($Matches[3] -eq $name -or $Matches[3] -replace " " -match ($name -replace "^Microsoft\.|Windows|^.*WhatsAppDesktop.*$" -replace "^$", "WhatsApp")) } | Select-Object -First 1
      if (-not $line) { Check $false "$name has a sign on the dock"; State | Where-Object { $_ -match "^item" }; continue }
      $at = $line -split " "; $older = @(State | Where-Object { $_ -match "^window" }); $was = $older.Count
      [M]::SetCursorPos([int]$at[1], [int]$at[2]) | Out-Null; [M]::mouse_event(1, 1, 0, 0, $none); Start-Sleep -Milliseconds 400; [M]::mouse_event(2, 0, 0, 0, $none); [M]::mouse_event(4, 0, 0, 0, $none); [M]::SetCursorPos(900, 400) | Out-Null
      $took = 0; $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt 9000) { $s = State; if (@($s | Where-Object { $_ -match "^window" }).Count -gt $was) { $took = $t.ElapsedMilliseconds; break } }
      $s = State; $hops = $s -match "^hops "; $says = "$which$(if ($moved) { ', the folder of an older version' }), ${name}: "
      if ($name -eq "Silent") { Check ("$hops" -eq "hops 0") "$says no window, and it hops no more ($hops)" } else { Check ($took -gt 0) "$says a window after $took ms" }
      Say "$which-$moved-$($name -replace '[^A-Za-z]')"
      $s | Where-Object { $_ -match "^window (\d+)" -and $_ -notin $older } | ForEach-Object { [M]::PostMessageW([IntPtr][long]($_ -split " ")[1], 0x10, $none, $none) | Out-Null }; Start-Sleep 3
      # Whatever is left of it goes, but not the one that hides.
      if ($name -ne "Hider") { Get-Process ([IO.Path]::GetFileNameWithoutExtension($kinds[$name])) -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue }; Start-Sleep 1
    }
    [M]::PostMessageW([M]::FindWindowW("Dockt", $nul), 0x10, $none, $none) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
  }
}
"$fails failed"; if ($fails) { exit 1 }
