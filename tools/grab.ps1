# A file taken from the desktop on the way: Windows+D, the file is picked up, Windows+D again while it is held, and it is let
# go in the program that comes back. Many times in a row, as once in a while it failed: with nothing special, with an empty
# window of another program over the screen, with a program that is slow to go away, with the D pressed before the Windows
# key, and by resting on the program's sign in the dock.
param([string]$Exe = ".\Dockt.exe", [string]$Old, [int]$Times = 8)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class L {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
  public delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  public static string Class(IntPtr h) { var s = new StringBuilder(99); GetClassNameW(h, s, 99); return s.ToString(); }
  public static string Under(int x, int y) { P p; p.x = x; p.y = y; return Class(GetAncestor(WindowFromPoint(p), 2)); }
  public static int[] Where(IntPtr h) { R r; GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
  // Whether a cover of ours lies over this place, and how many widgets lie over this window.
  public static bool Covered(int x, int y) { bool f = false; EnumWindows((h, l) => { R r; if (IsWindowVisible(h) && Class(h) == "DocktGlide" && GetWindowRect(h, out r) && x >= r.l && x < r.r && y >= r.t && y < r.b) { f = true; return false; } return true; }, IntPtr.Zero); return f; }
  public static int Over(IntPtr w) { int n = 0; EnumWindows((h, l) => { if (h == w) return false; if (IsWindowVisible(h) && Class(h) == "DocktDesk") n++; return true; }, IntPtr.Zero); return n; }
}
"@
[L]::SetProcessDPIAware() | Out-Null; $none = [IntPtr]::Zero; $fails = 0; $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds; "screen $($screen.Width)x$($screen.Height)"
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Picture($name) { $b = [Drawing.Bitmap]::new($screen.Width, $screen.Height); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $m = [IO.MemoryStream]::new(); $b.Save($m, $jpeg, $null); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace "(.{40})", '$1.'); $g.Dispose(); $b.Dispose() }
function To($x, $y) { [L]::SetCursorPos([int]$x, [int]$y) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none) }
function Go([double]$x, [double]$y, [double]$tx, [double]$ty, $steps = 10) { foreach ($i in 1..$steps) { To ($x + ($tx - $x) * $i / $steps) ($y + ($ty - $y) * $i / $steps); Start-Sleep -Milliseconds 20 } }
function Key($k, $up) { [L]::keybd_event($k, 0, $(if ($up) { 2 } else { 0 }), [UIntPtr]::Zero); Start-Sleep -Milliseconds 25 }
function WinD { Key 0x5B; Key 0x44; Key 0x44 $true; Key 0x5B $true }
function DWin { Key 0x44; Key 0x5B; Key 0x44 $true; Key 0x5B $true }
# The program that takes the file: large, and slow to go away when there is a file "slow.txt". And an empty one over all.
[IO.File]::WriteAllText("$PWD\taker.cs", @'
using System; using System.IO; using System.Drawing; using System.Threading; using System.Windows.Forms; using System.Runtime.InteropServices;
class Taker : Form {
  [DllImport("user32.dll")] static extern bool SetLayeredWindowAttributes(IntPtr h, int key, byte a, int how);
  bool veil; protected override CreateParams CreateParams { get { var p = base.CreateParams; if (Environment.GetCommandLineArgs().Length > 2) p.ExStyle |= 0x08080020; return p; } }
  protected override void WndProc(ref Message m) { if (m.Msg == 5 && (int)m.WParam == 1 && File.Exists("slow.txt")) Thread.Sleep(900); base.WndProc(ref m); }
  [STAThread] static void Main(string[] a) {
    var f = new Taker { Text = a[0], StartPosition = FormStartPosition.Manual, AllowDrop = true, BackColor = Color.SteelBlue, veil = a.Length > 1 }; var s = Screen.PrimaryScreen.Bounds;
    if (f.veil) { f.FormBorderStyle = FormBorderStyle.None; f.Bounds = s; f.Shown += (o, e) => SetLayeredWindowAttributes(f.Handle, 0, 0, 2); } else f.Bounds = a[0] == "Taker" ? new Rectangle(0, 50, s.Width, s.Height - 170) : new Rectangle(200, 120, 500, 300);
    f.DragEnter += (o, e) => e.Effect = DragDropEffects.Copy; f.DragOver += (o, e) => e.Effect = DragDropEffects.Copy;
    f.DragDrop += (o, e) => File.WriteAllLines("got.txt", (string[])e.Data.GetData("FileDrop"));
    Application.Run(f);
  }
}
'@)
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe "/out:$PWD\Taker.exe" /r:System.Windows.Forms.dll /r:System.Drawing.dll "$PWD\taker.cs"
Set-Content "$([Environment]::GetFolderPath('Desktop'))\grab me.txt" "DUNE"; (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 3
$name = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, "grab me"); $long = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, "grab me.txt")
$icon = $null; foreach ($c in "Progman", "WorkerW") { $h = [L]::FindWindowW($c, [NullString]::Value); if ($h -ne $none -and -not $icon) { $icon = [Windows.Automation.AutomationElement]::FromHandle($h).FindFirst("Descendants", [Windows.Automation.OrCondition]::new($name, $long)) } }
# Not every PC tells where it lies: on the one of GitHub it is the sixth in the first column.
if ($icon) { $r = $icon.Current.BoundingRectangle; $fx = [int]($r.X + $r.Width / 2); $fy = [int]($r.Y + $r.Height / 3) } else { $fx = 39; $fy = 520 }; "the file lies at $fx $fy, told: $([bool]$icon)"
Copy-Item "$PWD\Taker.exe" "$PWD\Other.exe"; Start-Process "$PWD\Other.exe" "Other"; Start-Process "$PWD\Taker.exe" "Taker"; Start-Sleep 3; $taker = [L]::FindWindowW([NullString]::Value, "Taker"); $mx = $screen.Width / 2; $my = $screen.Height * 0.6
$env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; $env:KASHKOOL_STYLE = "$PWD\grab-style"; New-Item -ItemType Directory -Force $env:KASHKOOL_STYLE | Out-Null
function Round-Of($turn, $kind) {
  $got = 0; $waits = @(); $start = 0; $over = 0; $why = @()
  foreach ($n in 1..$Times) {
    Remove-Item got.txt -ErrorAction SilentlyContinue; To $mx $my
    # Each second time the desktop had the keyboard last, as it has after a file was carried away from it.
    if ($n % 2) { [L]::SetForegroundWindow($taker) | Out-Null; Start-Sleep -Milliseconds 200 }
    WinD; $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt 3500 -and ([L]::Covered($fx, $fy) -or [L]::Under($fx, $fy) -notin "Progman", "WorkerW")) { Start-Sleep -Milliseconds 15 }; $waits += $t.ElapsedMilliseconds
    # Nobody waits longer than this for a file that is seen already.
    $rest = 900 - $t.ElapsedMilliseconds; if ($rest -gt 0) { Start-Sleep -Milliseconds $rest }
    To $fx $fy; Start-Sleep -Milliseconds 120; [L]::mouse_event(2, 0, 0, 0, $none); Start-Sleep -Milliseconds 60; Go $fx $fy $mx ($my - 60); Start-Sleep -Milliseconds 150
    if ($kind -eq "dock") { Go $mx ($my - 60) $script:sign[0] $script:sign[1]; foreach ($i in 1..30) { To ($script:sign[0] + $i % 2) $script:sign[1]; Start-Sleep -Milliseconds 40 }; Go $script:sign[0] $script:sign[1] $mx $my } elseif ($kind -eq "D first") { DWin } else { WinD }
    foreach ($i in 1..30) { To ($mx + $i % 3) $my; Start-Sleep -Milliseconds 40 }
    $find = [L]::FindWindowW("DocktFind", [NullString]::Value); if ($find -ne $none -and [L]::IsWindowVisible($find)) { $start++ }; $w = [L]::Over($taker); if ($w) { $over++ }
    [L]::mouse_event(4, 0, 0, 0, $none); Start-Sleep -Milliseconds 500
    if (Test-Path got.txt) { $got++ } else { $why += "$n under the mouse: $([L]::Under($mx, $my)), away: $([L]::IsIconic($taker)), in front: $([L]::Class([L]::GetForegroundWindow()))"; if ($why.Count -eq 1) { Picture "$turn-$($kind -replace ' ')-$n" | Write-Host } }
    # Whatever happened, the next round begins with the windows there.
    foreach ($i in 1..3) { if ([L]::IsIconic($taker)) { WinD; Start-Sleep 3 } }; Start-Sleep -Milliseconds 700
  }
  $ok = $got -eq $Times -and -not $start -and -not $over; $slow = ($waits | Measure-Object -Maximum).Maximum; if ($kind -ne "slow" -and $slow -gt 1000) { $ok = $false }
  "$(if ($turn -eq 'before') { '        before' } elseif ($ok) { 'ok      now' } else { 'FAILED  now' }) ${kind}: $got of $Times files arrived, the desktop free after $($waits -join ' ') ms, Start open $start times, widgets over the program $over times $($why -join '; ')"
  if ($turn -eq "now" -and -not $ok) { $script:fails++ }
}
foreach ($turn in @(@($Old, "before"), @($Exe, "now")) | Where-Object { $_[0] }) {
  $env:DOCKT_FOLDER = "$PWD\grab-$($turn[1])"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ncursors=0`r`ntile_used=1`r`n"); [IO.File]::WriteAllText("$env:DOCKT_FOLDER\desk.txt", "clock`t700`t80`t1`r`npc`t700`t240`t1"); Start-Process $turn[0]; Start-Sleep 9
  $f = "$env:DOCKT_FOLDER\dock.txt"; [L]::PostMessageW([L]::FindWindowW("DocktDock", [NullString]::Value), 0x8047, $none, $none) | Out-Null; Start-Sleep 1; $line = (Get-Content $f | Where-Object { $_ -match "^item .*Taker" } | Select-Object -First 1); "in the dock: $line"; $script:sign = @([int]($line -split " ")[1], [int]($line -split " ")[2])
  $here = $turn[1]
  Round-Of $here "plain"
  $veil = Start-Process "$PWD\Other.exe" "Veil", "veil", "x" -PassThru; Start-Sleep 2; Round-Of $here "empty window over all"; $veil | Stop-Process -Force; Start-Sleep 1
  Set-Content slow.txt "1"; Round-Of $here "slow"; Remove-Item slow.txt
  Round-Of $here "D first"; Round-Of $here "dock"
  [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, $none, $none) | Out-Null; Start-Sleep 2; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
}
"$fails failed"; if ($fails) { exit 1 }
