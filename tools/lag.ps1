# A browser beside Dockt: how many pictures a moving page draws each second and its longest wait, without Dockt, with it,
# and with its tiling, at rest and after a window was carried. And what Dockt itself works while nothing moves.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public static class M {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  public static string Title(IntPtr h) { var s = new StringBuilder(200); GetWindowTextW(h, s, 200); return s.ToString(); }
}
"@
[M]::SetProcessDPIAware() | Out-Null
$nul = [NullString]::Value; $none = [IntPtr]::Zero; $script:fails = 0
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Set-DisplayResolution -Width 1920 -Height 1080 -Force -ErrorAction SilentlyContinue; Start-Sleep 3; (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
# The page counts its own pictures, and says each second in its title how many there were and the longest wait between two.
$page = "$PWD\lag.html"; [IO.File]::WriteAllText($page, @'
<!doctype html><title>lag</title><style>body{margin:0;background:#223;overflow:hidden}i{position:absolute;width:60px;height:60px;border-radius:12px;background:#8cf}</style><script>
const all=[...Array(24)].map((_,n)=>{const i=document.createElement('i');document.body?.append(i);return i});addEventListener('load',()=>all.forEach(i=>document.body.append(i)));
let n=0,worst=0,last=performance.now(),from=last;function step(t){n++;worst=Math.max(worst,t-last);last=t;all.forEach((i,k)=>i.style.transform=`translate(${300+260*Math.sin(t/700+k)}px,${260+220*Math.cos(t/900+k*2)}px)`);if(t-from>=1000){document.title='lag '+n+' '+Math.round(worst);n=0;worst=0;from=t}requestAnimationFrame(step)}requestAnimationFrame(step)</script>
'@)
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
function Browser { Get-Process msedge -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like "lag*" } | Select-Object -First 1 }
function Time($name) { (Get-Process $name -ErrorAction SilentlyContinue | ForEach-Object { try { $_.TotalProcessorTime.TotalMilliseconds } catch { 0 } } | Measure-Object -Sum).Sum }
# So many seconds of the page: the middle of its counts, and the longest wait.
function Count($seconds) { $w = (Browser).MainWindowHandle; $seen = @(); $worst = 0; $d = Time "Dockt"; $m = Time "dwm"; $was = ""
  foreach ($k in 1..($seconds * 5)) { Start-Sleep -Milliseconds 200; $t = [M]::Title($w); if ($t -ne $was -and $t -match '^lag (\d+) (\d+)') { $was = $t; $seen += [int]$Matches[1]; $worst = [Math]::Max($worst, [int]$Matches[2]) } }
  $sorted = @($seen | Sort-Object); @{ Rate = $(if ($sorted) { $sorted[[int][Math]::Floor($sorted.Count / 2)] } else { 0 }); Worst = $worst; Dockt = [int]((Time "Dockt") - $d) / $seconds; Dwm = [int]((Time "dwm") - $m) / $seconds } }
$result = @{}
foreach ($turn in @("", 0, "alone"), @($Old, 0, "before"), @($Old, 1, "before, tiling"), @($Exe, 0, "now"), @($Exe, 1, "now, tiling"), @("", 0, "alone again")) {
  if ($turn[2] -match "before" -and -not $Old) { continue }
  if ($turn[0]) {
    $env:DOCKT_FOLDER = "$PWD\lag-$($turn[2] -replace '\W')"; $env:KASHKOOL_STYLE = "$PWD\lag-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
    [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Mac`r`ndark=1`r`ndock=1`r`ncursors=0`r`ntiling=$($turn[1])`r`ntile_used=1`r`n"); Start-Process $turn[0]; Start-Sleep 9
  }
  $one = Start-Process notepad -PassThru; Start-Sleep 3
  Start-Process $edge "--app=file:///$($page -replace '\\', '/')", "--user-data-dir=$PWD\edge-lag", "--no-first-run", "--no-default-browser-check", "--window-size=1000,700", "--window-position=300,150"; Start-Sleep 10; [M]::SetCursorPos(1700, 950) | Out-Null
  $rest = Count 10
  # Carried about for a while and let go: two seconds later it has to be as before.
  $r = New-Object M+R; [M]::GetWindowRect((Browser).MainWindowHandle, [ref]$r) | Out-Null; $x = $r.l + 300; $y = $r.t + 14; [M]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 300; [M]::mouse_event(2, 0, 0, 0, $none)
  foreach ($k in 1..120) { [M]::SetCursorPos($x + [int](400 * [Math]::Sin($k / 19)), $y + [int](90 * [Math]::Sin($k / 11)) + 60) | Out-Null; Start-Sleep -Milliseconds 15 }; [M]::mouse_event(4, 0, 0, 0, $none); [M]::SetCursorPos(1700, 950) | Out-Null; Start-Sleep 3
  $after = Count 10; $result[$turn[2]] = $rest, $after
  foreach ($k in @("at rest", $rest), @("after a window was carried", $after)) { $c = $k[1]; "        {0,-16} {1,-27} {2,3} pictures a second, longest wait {3,4} ms, Dockt works {4,4:0} and Windows' compositor {5,4:0} ms a second" -f $turn[2], $k[0], $c.Rate, $c.Worst, $c.Dockt, $c.Dwm }
  if ($turn[0]) { [M]::PostMessageW([M]::FindWindowW("Dockt", $nul), 0x8006, $none, $none) | Out-Null; Start-Sleep 1; Get-Content "$env:DOCKT_FOLDER\state.txt" -ErrorAction SilentlyContinue | Where-Object { $_ -match "^(beat|tile|glide|astray)" } | ForEach-Object { "          $_" } }
  $b = Browser; if ($b) { [M]::PostMessageW($b.MainWindowHandle, 0x10, $none, $none) | Out-Null }; Stop-Process $one.Id -Force -ErrorAction SilentlyContinue; Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
  if ($turn[0]) { [M]::PostMessageW([M]::FindWindowW("Dockt", $nul), 0x10, $none, $none) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force }; Start-Sleep 3
}
$alone = [Math]::Min($result["alone"][0].Rate, $result["alone again"][0].Rate)
foreach ($name in "now", "now, tiling") { foreach ($k in 0, 1) { $c = $result[$name][$k]; $good = $alone -gt 0 -and $c.Rate -ge $alone * 0.85 -and $c.Dockt -le 25; "{0}  {1}, {2}: {3} pictures a second where the browser alone has {4}, Dockt works {5:0} ms a second" -f $(if ($good) { "ok    " } else { $script:fails++; "FAILED" }), $name, ("at rest", "after a window was carried")[$k], $c.Rate, $alone, $c.Dockt } }
"$($script:fails) failed"; if ($script:fails) { exit 1 }
