# Every page of the open notch, in and out, slowly, quickly and turned round halfway: what stood there goes exactly as
# the page comes, so that no picture ever shows the board half empty. Time runs slower, to see every step.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "", [int]$Slow = 5)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  public static int[] Where(IntPtr h) { R r; GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] m, uint f);
  public static int Size(int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsW(m, 0); }
  // How many points of each strip of 20 stand out from the one to their right: words, signs and pictures, no plain ground.
  public static int[] Strips(byte[] b, int stride, int w, int h) {
    var n = new int[w / 20]; for (int y = 4; y < h - 4; y += 2) for (int x = 0; x + 3 < n.Length * 20; x += 2) { int i = y * stride + x * 4, j = i + 8;
      if (Math.Abs(b[i] - b[j]) + Math.Abs(b[i + 1] - b[j + 1]) + Math.Abs(b[i + 2] - b[j + 2]) > 30) n[x / 20]++; } return n;
  }
}
"@
[L]::SetProcessDPIAware() | Out-Null; "size $([L]::Size(1920, 1080))"; Start-Sleep 3; $fails = 0; $none = [IntPtr]::Zero
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
$W = 1240; $H = 470; $X = 340; $b = New-Object Drawing.Bitmap $W, $H; $g = [Drawing.Graphics]::FromImage($b)
function Notch { [L]::FindWindowW("DocktNotch", [NullString]::Value) }
function Sheet { [L]::FindWindowW("DocktSheet", [NullString]::Value) }
function State { $f = "$env:DOCKT_FOLDER\notch.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW((Notch), 0x8069, $none, $none) | Out-Null; foreach ($n in 1..20) { Start-Sleep -Milliseconds 60; if (Test-Path $f) { break } }; Get-Content $f -ErrorAction SilentlyContinue }
function Look {
  $g.CopyFromScreen($X, 0, 0, 0, $b.Size); $k = $b.LockBits((New-Object Drawing.Rectangle 0, 0, $W, $H), "ReadOnly", "Format32bppArgb"); $all = New-Object byte[] ($k.Stride * $H)
  [Runtime.InteropServices.Marshal]::Copy($k.Scan0, $all, 0, $all.Length); $b.UnlockBits($k); , [L]::Strips($all, $k.Stride, $W, $H)
}
function Say($name) { $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $null); Write-Host ("LOOK $name " + [Convert]::ToBase64String($m.ToArray())) }
function Point($hit) { $z = (State) -match "zone .* $([regex]::Escape($hit))$" | Select-Object -First 1; if ($z) { $n = $z -split " "; , @([int](([int]$n[1] + [int]$n[3]) / 2), [int](([int]$n[2] + [int]$n[4]) / 2)) } }
function Click { [L]::mouse_event(2, 0, 0, 0, $none); [L]::mouse_event(4, 0, 0, 0, $none) }
function Escape { [L]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero); [L]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero) }
$script:clock = [Diagnostics.Stopwatch]::StartNew()
# Looks without a pause for this long. The emptiest look of all is kept as a picture.
function Watch($ms, $list) { $end = $clock.ElapsedMilliseconds + $ms; while ($clock.ElapsedMilliseconds -lt $end) { $s = Look; $list.Add($s); $n = Sum $s; if ($n -lt $script:low) { $script:low = $n; if ($script:kept) { $script:kept.Dispose() }; $script:kept = $b.Clone() } } }
function Sum($s) { $n = 0; for ($i = $script:from; $i -lt $script:to; $i++) { $n += $s[$i] }; $n }
foreach ($turn in @(@($Old, "before"), @($Exe, "now")) | Where-Object { $_[0] }) {
  $env:DOCKT_FOLDER = "$PWD\pages-$($turn[1])"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; $env:DOCKT_SLOW = "$Slow"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ntown=Riyadh`r`nmore=date,weather`r`n"); (New-Object -ComObject Shell.Application).MinimizeAll(); [L]::SetCursorPos(300, 700) | Out-Null; Start-Process $turn[0]; Start-Sleep 10
  [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x8044, [IntPtr]1, $none) | Out-Null; Start-Sleep 2
  [L]::SetCursorPos(960, 14) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); Start-Sleep 9; Look | Out-Null; Say "$($turn[1])-board"
  foreach ($hit in "Part(0)", "Part(1)", "Screen", "Sky", "Clock", "Day(12)", "Notes", "Arrow(0)", "Arrow(1)", "Arrow(4)", "Arrow(6)", "Arrow(7)") {
    # A page that took the board with it on its way out: the board is opened again, so that every page has its turn.
    $p = Point $hit; if (-not $p) { "        $($turn[1]): the board was gone before $hit"; [L]::SetCursorPos(300, 900) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); Start-Sleep 5; [L]::SetCursorPos(960, 14) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); Start-Sleep 9; $p = Point $hit }
    if (-not $p) { "FAILED  $($turn[1]), ${hit}: it is not on the board"; if ($turn[1] -eq "now") { $fails++ }; continue }
    foreach ($way in "in and out", "turned round", "quickly") {
      [L]::SetCursorPos($p[0], $p[1]) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); Start-Sleep -Milliseconds 900
      $looks = New-Object Collections.Generic.List[object]; $script:low = [int]::MaxValue; $script:from = 0; $script:to = [int]($W / 20); $rest = Look
      if ($way -eq "in and out" -and $script:kept) { $script:kept.Dispose(); $script:kept = $null }
      # Where the page will lie is known as soon as its window is there.
      Click; foreach ($n in 1..60) { if ([L]::IsWindowVisible((Sheet))) { break }; Start-Sleep -Milliseconds 10 }
      $r = [L]::Where((Sheet)); $script:from = [Math]::Max(0, [int][Math]::Ceiling(($r[0] - $X) / 20)); $script:to = [Math]::Min([int]($W / 20), [int][Math]::Floor(($r[2] - $X) / 20)); $was = Sum $rest
      if ($way -eq "in and out") { Watch (450 * $Slow) $looks; $page = Sum $looks[$looks.Count - 1]; Say "$($turn[1])-page-$($hit -replace '\W')"; Escape; Watch (450 * $Slow) $looks }
      elseif ($way -eq "turned round") { Watch (90 * $Slow) $looks; Escape; Watch (500 * $Slow) $looks }
      else { Watch (30 * $Slow) $looks; Escape; Watch (60 * $Slow) $looks; if (-not [L]::IsWindowVisible((Sheet))) { Click }; Watch (120 * $Slow) $looks; Escape; Watch (500 * $Slow) $looks }
      # One that is on its way out has its time: a second Escape would rightly take the board too.
      foreach ($n in 1..40) { if (-not [L]::IsWindowVisible((Sheet))) { break }; if ($n -gt 14) { Escape }; Start-Sleep -Milliseconds 250 }
      $least = [Math]::Min($was, $page); $empty = @($looks | Where-Object { (Sum $_) -lt 0.45 * $least }).Count; Start-Sleep -Milliseconds 300; $after = Sum (Look)
      $line = "$($turn[1]), ${hit}, ${way}: half empty in $empty of $($looks.Count) looks; before $was, page $page, least $($script:low), after $after"
      if ($empty -eq 0 -and $after -gt 0.8 * $was) { "ok      $line" } else { "FAILED  $line"; if ($turn[1] -eq "now") { $fails++ }; if ($script:kept) { $m = New-Object IO.MemoryStream; $script:kept.Save($m, $jpeg, $null); "LOOK $($turn[1])-$($hit -replace '\W')-$($way -replace ' ') " + [Convert]::ToBase64String($m.ToArray()) } }
    }
  }
  [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, $none, $none) | Out-Null; Start-Sleep 4; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force
}
"$fails failed"; exit $(if ($fails) { 1 } else { 0 })
