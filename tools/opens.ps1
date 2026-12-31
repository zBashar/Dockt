# While tiling is on a program is opened and looked at without a pause, from the first moment it is seen: it may never
# be gone from sight again on the way to its place. With Kept and with an ordinary program, alone and beside another
# window, by the version people have and by this one.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  // How many points are neither those of the bare desktop nor of the flat window that lies there already.
  public static int Other(byte[] b, byte[] bare, int stride, int w, int h) {
    int n = 0; for (int y = 60; y < h - 90; y += 4) for (int x = 0; x < w; x += 4) { int i = y * stride + x * 4;
      if (Math.Abs(b[i] - bare[i]) + Math.Abs(b[i + 1] - bare[i + 1]) + Math.Abs(b[i + 2] - bare[i + 2]) < 24) continue;
      if (Math.Abs(b[i] - 128) < 12 && Math.Abs(b[i + 1] - 128) < 12 && b[i + 2] < 12) continue; n++; } return n;
  }
}
"@
[L]::SetProcessDPIAware() | Out-Null; $fails = 0; $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Look($name = "") {
  $b = New-Object Drawing.Bitmap $screen.Width, $screen.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose()
  if ($name) { $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $null); Write-Host ("LOOK $name " + [Convert]::ToBase64String($m.ToArray())) }
  $k = $b.LockBits((New-Object Drawing.Rectangle 0, 0, $b.Width, $b.Height), "ReadOnly", "Format32bppArgb"); $script:stride = $k.Stride; $all = New-Object byte[] ($k.Stride * $b.Height)
  [Runtime.InteropServices.Marshal]::Copy($k.Scan0, $all, 0, $all.Length); $b.UnlockBits($k); $b.Dispose(); , $all
}
function Shut { Get-Process Kept, charmap -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { $_.CloseMainWindow() | Out-Null }; Start-Sleep 3 }
curl.exe -sSL -o Kept-Setup.exe https://github.com/zBashar/Kept/releases/download/test/Kept-Setup.exe; $p = Start-Process .\Kept-Setup.exe -ArgumentList "/quiet", "/default" -PassThru; "setup ended $($p.WaitForExit(120000))"; Start-Sleep 5
$kept = @("$env:ProgramFiles\Kept\Kept.exe", "$env:LOCALAPPDATA\Programs\Kept\Kept.exe", "$env:LOCALAPPDATA\Kept\Kept.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1; "Kept: $kept $((Get-Item $kept -ErrorAction SilentlyContinue).VersionInfo.ProductVersion)"
if ($kept) { Start-Process $kept; Start-Sleep 25; Shut }
$flat = 'Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $f = New-Object Windows.Forms.Form; $f.Text = "Flat"; $f.StartPosition = "Manual"; $f.Bounds = New-Object Drawing.Rectangle 60, 120, 500, 400; $f.BackColor = [Drawing.Color]::Teal; $f.ShowDialog()'
foreach ($turn in @(@($Old, "before"), @($Exe, "now")) | Where-Object { $_[0] }) {
  $env:DOCKT_FOLDER = "$PWD\opens-$($turn[1])"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ntiling=1`r`nlayout=0`r`ntile_used=1`r`n")
  (New-Object -ComObject Shell.Application).MinimizeAll(); [L]::SetCursorPos(($screen.Width - 6), 400) | Out-Null; Start-Process $turn[0]; Start-Sleep 10; $bare = Look "$($turn[1])-bare"; $beside = $null
  foreach ($with in "alone", "beside another") {
    if ($with -ne "alone") { $beside = Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($flat))) -PassThru; Start-Sleep 8 }
    foreach ($what in @(@("Kept", $kept), @("Character Map", "charmap.exe")) | Where-Object { $_[1] }) { foreach ($round in 1..3) {
      $still = [L]::Other((Look), $bare, $stride, $screen.Width, $screen.Height); $least = $still + 700
      Start-Process $what[1]; $clock = [Diagnostics.Stopwatch]::StartNew(); $since = 0; $looks = @()
      while ($clock.ElapsedMilliseconds -lt 25000 -and ($since -eq 0 -or $clock.ElapsedMilliseconds -lt $since + 2000)) {
        $n = [L]::Other((Look), $bare, $stride, $screen.Width, $screen.Height)
        if ($since -eq 0 -and $n -gt $least) { $since = $clock.ElapsedMilliseconds }
        if ($since) { $looks += , @(($clock.ElapsedMilliseconds - $since), $n) }
      }
      $gone = @($looks | Where-Object { $_[1] -le $least }).Count; $first = if ($looks.Count) { ($looks | Select-Object -First 14 | ForEach-Object { "$($_[0]):$($_[1])" }) -join " " } else { "" }
      $line = "$($turn[1]), $($what[0]) $with, ${round}: gone in $gone of $($looks.Count) looks (at rest $still) $first"
      if ($looks.Count -gt 8 -and ($gone -eq 0 -or $turn[1] -eq "before")) { "ok      $line" } else { "FAILED  $line"; $fails++ }
      if ($round -eq 1) { Look "$($turn[1])-$($what[0] -replace ' ')-$($with -replace ' ')" | Out-Null }
      Shut
    } }
  }
  if ($beside) { $beside | Stop-Process -Force }
  [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 4
}
"$fails failed"; exit $(if ($fails) { 1 } else { 0 })
