# The search's results: the one under the pointer is the one that is chosen, from the first to the last, in the notch and
# from a bar, also in Arabic. The version before chose the one below, as it left out the notch's own row with the time.
param([string]$Exe = ".\Dockt.exe", [string]$Old)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  public static int[] Where(IntPtr h) { R r; GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
[L]::SetProcessDPIAware() | Out-Null; $fails = 0; $none = [IntPtr]::Zero; $env:DOCKT_QUIET = "1"; $spots = @{}
function Finder { [L]::FindWindowW("DocktFind", [NullString]::Value) }
function Found { $f = "$env:DOCKT_FOLDER\find.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW((Finder), 0x8022, $none, $none) | Out-Null; foreach ($n in 1..40) { Start-Sleep -Milliseconds 50; if (Test-Path $f) { break } }; Start-Sleep -Milliseconds 60; Get-Content $f }
function Point-At($exe, $name, $way, $more) {
  $env:DOCKT_FOLDER = "$PWD\rows-$name-$way"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "dark=1`r`ndock=1`r`ncursors=0`r`n$more")
  [L]::SetCursorPos(20, 500) | Out-Null; Start-Process $exe; Start-Sleep 6
  [L]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); [L]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero); Start-Sleep 2
  [Windows.Forms.SendKeys]::SendWait("c"); Start-Sleep 2
  $f = Found; $names = @($f | Where-Object { $_ -like "found *" } | ForEach-Object { ($_.Substring(6) -split "`t")[0] }); $r = [L]::Where((Finder))
  # Where the rows are is asked of the new version; the old one draws them at the same places.
  if ($name -eq "now") { $o = ($f | Where-Object { $_ -like "origin *" }) -split " "; $spots[$way] = @($f | Where-Object { $_ -like "row *" } | ForEach-Object { $n = $_ -split " "; $x = [int]$o[1] + [int]$n[2]; if ($way -eq "Arabic") { $x = $r[2] - $r[0] - $x }; , @($x, ([int]$o[2] + [int]$n[3])) }) }
  $right = 0; $told = @(); $n = [Math]::Min($names.Count, $spots[$way].Count)
  for ($i = 0; $i -lt $n; $i++) {
    $s = $spots[$way][$i]; [L]::SetCursorPos($r[0] + $s[0], $r[1] + $s[1]) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); Start-Sleep -Milliseconds 300
    $card = (Found | Where-Object { $_ -like "card *" }) -replace "^card "; if ($card -eq $names[$i]) { $right++ } else { $told += "on $($names[$i]): $card" }
  }
  $ok = $n -ge 3 -and $right -eq $n
  "$(if ($name -eq 'before') { '        before' } elseif ($ok) { 'ok      now' } else { 'FAILED  now' }) ${way}: $right of $n are the ones under the pointer $($told -join '; ')"
  if ($name -eq "now" -and -not $ok) { $script:fails++; $f | Select-Object -First 40 }
  [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, $none, $none) | Out-Null; Start-Sleep 2; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force
}
$ways = [ordered]@{ "Liquid Glass" = "look=Liquid Glass`r`n"; Mac = "look=Mac`r`n"; Kashkool = "look=Kashkool`r`n"; Arabic = "look=Windows`r`nlanguage=ar`r`n"; Bar = "look=Windows`r`nnotch=0`r`n" }
foreach ($w in $ways.Keys) { Point-At $Exe "now" $w $ways[$w]; if ($Old) { Point-At $Old "before" $w $ways[$w] } }
"$fails failed"; if ($fails) { exit 1 }
