# A program that draws nothing while its size changes, as Illustrator does as long as a mouse button is held, with a panel
# of tools of its own: made here, green when it is drawn, magenta when it is not, its panel blue. While another window is
# dragged over it, and with Windows+D there and back, magenta is never seen, and the panel goes where its program goes.
# And the Windows key pressed right after Windows+D never opens Windows' own Start.
param([string]$Exe = ".\Dockt.exe", [string]$Old)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$inner = @("System.Private.Windows.Core", "System.Private.Windows.GdiPlus" | ForEach-Object { "$PSHOME\$_.dll" } | Where-Object { Test-Path $_ })
Add-Type -ErrorAction Stop -ReferencedAssemblies (@("System.Drawing.Common", "System.Drawing.Primitives", "System.Collections", "System.Runtime", "System.Runtime.InteropServices", "System.Threading", "System.Threading.Thread", "System.Windows.Forms") + $inner) @"
using System; using System.Collections.Generic; using System.Drawing; using System.Drawing.Imaging; using System.Text; using System.Threading; using System.Runtime.InteropServices;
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
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  public static int Front() { uint p; GetWindowThreadProcessId(GetForegroundWindow(), out p); return (int)p; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] m, uint f);
  public static int Size(int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsW(m, 0); }
  // Looks at the screen again and again: how much of each colour there is, and how far right the blue and the green reach.
  static Thread eye; static volatile bool on; public static List<string> Seen = new List<string>(); public static byte[] Worst; static int most;
  public static void Begin() { Seen = new List<string>(); Worst = null; most = 0; on = true; eye = new Thread(Look); eye.Start(); }
  public static void End() { on = false; eye.Join(); }
  static void Look() {
    var watch = Environment.TickCount64; var b = new Bitmap(1920, 1080, PixelFormat.Format32bppArgb); var g = Graphics.FromImage(b); var row = new byte[1920 * 4];
    while (on) {
      long at = Environment.TickCount64 - watch; g.CopyFromScreen(0, 0, 0, 0, b.Size); var k = b.LockBits(new Rectangle(0, 0, 1920, 1080), ImageLockMode.ReadOnly, b.PixelFormat);
      int magenta = 0, blue = 0, green = 0, blueRight = -1, blueLeft = 9999, greenRight = -1;
      for (int y = 4; y < 1080; y += 8) { Marshal.Copy(k.Scan0 + y * k.Stride, row, 0, row.Length); for (int x = 0; x < 1920; x += 4) { int B = row[x * 4], G = row[x * 4 + 1], R = row[x * 4 + 2];
        if (R > 235 && G < 25 && B > 235) magenta++; else if (R < 25 && G < 25 && B > 235) { blue++; if (x > blueRight) blueRight = x; if (x < blueLeft) blueLeft = x; } else if (R < 25 && G > 190 && G < 215 && B < 25) { green++; if (x > greenRight) greenRight = x; } } }
      b.UnlockBits(k); Seen.Add(at + " " + magenta + " " + blue + " " + blueLeft + " " + blueRight + " " + green + " " + greenRight);
      if (magenta > most) { most = magenta; var s = new Bitmap(b, 960, 540); var m = new System.IO.MemoryStream(); s.Save(m, ImageFormat.Jpeg); Worst = m.ToArray(); }
      Thread.Sleep(4);
    }
  }
}
"@
[L]::SetProcessDPIAware() | Out-Null; "size $([L]::Size(1920, 1080))"; Start-Sleep 3; $fails = 0; $none = [IntPtr]::Zero; $nul = [NullString]::Value; $env:DOCKT_QUIET = "1"
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$PWD\Adobe Test" | Out-Null
[IO.File]::WriteAllText("$PWD\made.cs", @'
using System; using System.Drawing; using System.Windows.Forms;
class Drawer : Form {
  // Stripes stand for what it has drawn: an empty window has none. With a large file open it takes its time.
  protected override void OnPaint(PaintEventArgs e) { if (blank) return; using (var a = new SolidBrush(Color.FromArgb(0, 192, 0))) using (var b = new SolidBrush(Color.FromArgb(0, 213, 0))) for (int y = 0; y < Height; y += 6) e.Graphics.FillRectangle(y % 12 == 0 ? a : b, 0, y, Width, 6); }
  int since = -10000; bool blank; Timer t = new Timer();
  Drawer() { Text = "Drawer"; StartPosition = FormStartPosition.Manual; Bounds = new Rectangle(100, 100, 900, 700); BackColor = Color.FromArgb(0, 200, 0); t.Interval = 30; t.Tick += (s, e) => { if (blank && Control.MouseButtons == MouseButtons.None && Environment.TickCount - since > 1500) { blank = false; BackColor = Color.FromArgb(0, 200, 0); Invalidate(); } }; t.Start();
    Shown += (s, e) => { var p = new Form { Text = "Panel", FormBorderStyle = FormBorderStyle.FixedToolWindow, StartPosition = FormStartPosition.Manual, BackColor = Color.FromArgb(0, 0, 255), ShowInTaskbar = false, Size = new Size(200, 160), Location = new Point(Right - 260, Top + 120) }; p.Show(this); SizeChanged += (a, b) => { blank = true; since = Environment.TickCount; BackColor = Color.FromArgb(255, 0, 255); }; t.Tick += (a, b) => { var to = new Point(Right - 260, Top + 120); if (!blank && WindowState == FormWindowState.Normal && p.Location != to) p.Location = to; }; }; }
  [STAThread] static void Main(string[] a) { Application.EnableVisualStyles(); if (a.Length == 0) Application.Run(new Drawer()); else Application.Run(new Form { Text = a[0], StartPosition = FormStartPosition.Manual, Bounds = new Rectangle(700, 200, 700, 500), BackColor = Color.FromArgb(230, 140, 20) }); }
}
'@)
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe "/out:$PWD\Adobe Test\Drawer.exe" /r:System.Windows.Forms.dll /r:System.Drawing.dll "$PWD\made.cs"; Copy-Item "Adobe Test\Drawer.exe" Other.exe
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
function Key($k, $up) { [L]::keybd_event($k, 0, $(if ($up) { 2 } else { 0 }), [UIntPtr]::Zero) }
function WinD { Key 0x5B; Key 0x44; Start-Sleep -Milliseconds 40; Key 0x44 1; Key 0x5B 1 }
function Hand($x, $y) { [L]::SetCursorPos($x, $y) | Out-Null; [L]::mouse_event(1, 0, 0, 0, $none) }
function Drag($fx, $fy, $tx, $ty) { Hand $fx $fy; Start-Sleep -Milliseconds 200; [L]::mouse_event(2, 0, 0, 0, $none); foreach ($i in 1..30) { Hand ([int]($fx + ($tx - $fx) * $i / 30)) ([int]($fy + ($ty - $fy) * $i / 30)); Start-Sleep -Milliseconds 15 }; Start-Sleep -Milliseconds 1800; [L]::mouse_event(4, 0, 0, 0, $none) }
function Check($name, $ok, $what) { if ($name -eq "before") { "        before $what" } elseif ($ok) { "ok      now $what" } else { "FAILED  now $what"; $script:fails++ } }
function Told($name, $what) { $all = @([L]::Seen | ForEach-Object { , @($_ -split " " | ForEach-Object { [int]$_ }) }); $bad = @($all | Where-Object { $_[1] -gt 40 }); Check $name ($bad.Count -eq 0 -and $all.Count -gt 25) "${what}: seen undrawn in $($bad.Count) of $($all.Count) pictures$(if ($bad) { ", from $($bad[0][0]) to $($bad[-1][0]) ms, at most $(($bad | ForEach-Object { $_[1] } | Measure-Object -Maximum).Maximum) points" })"
  if ([L]::Worst) { Write-Host "LOOK $name-$($what -replace '\W') $([Convert]::ToBase64String([L]::Worst))" } }
foreach ($name in $(if ($Old) { "before", "now" } else { "now" })) {
  $env:DOCKT_FOLDER = "$PWD\blank-$name"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ncursors=0`r`ntiling=1`r`ntile_used=1`r`n")
  Hand 960 900; Start-Process $(if ($name -eq "now") { $Exe } else { $Old }); Start-Sleep 6
  $own = @(Start-Process "$PWD\Adobe Test\Drawer.exe" -PassThru); Start-Sleep 3; $own += Start-Process "$PWD\Other.exe" "One" -PassThru; Start-Sleep 3; $own += Start-Process "$PWD\Other.exe" "Two" -PassThru; Start-Sleep 4
  $d = [L]::Where([L]::FindWindowW($nul, "Drawer")); $o = [L]::Where([L]::FindWindowW($nul, "Two")); "        $name Drawer $d, Two $o"
  [L]::Begin(); Drag ($o[0] + 120) ($o[1] + 15) ([int](($d[0] + $d[2]) / 2)) ([int](($d[1] + $d[3]) / 2)); Start-Sleep 4; [L]::End(); Told $name "another window dragged over it"
  $e = [L]::Where([L]::FindWindowW($nul, "Drawer")); Check $name (($e -join " ") -ne ($d -join " ")) "it made room: $d, then $e"
  # Once more, right after the first time, while it has not drawn itself yet.
  $o = [L]::Where([L]::FindWindowW($nul, "Two")); $d = [L]::Where([L]::FindWindowW($nul, "Drawer")); [L]::Begin(); Drag ($o[0] + 120) ($o[1] + 15) ([int](($d[0] + $d[2]) / 2)) ([int](($d[1] + $d[3]) / 2)); Start-Sleep -Milliseconds 300
  $o = [L]::Where([L]::FindWindowW($nul, "Two")); $d = [L]::Where([L]::FindWindowW($nul, "Drawer")); Drag ($o[0] + 120) ($o[1] + 15) ([int](($d[0] + $d[2]) / 2)) ([int](($d[1] + $d[3]) / 2)); Start-Sleep 4; [L]::End(); Told $name "dragged over it twice, one right after the other"
  Hand 960 900; $e = [L]::Where([L]::FindWindowW($nul, "Drawer")); $p = [L]::Where([L]::FindWindowW($nul, "Panel")); Start-Sleep 1
  [L]::Begin(); WinD; Start-Sleep 2; [L]::End(); Told $name "Windows+D, away"
  $all = @([L]::Seen | ForEach-Object { , @($_ -split " " | ForEach-Object { [int]$_ }) }); $left = ($e[0] + $e[2]) / 2 -lt 960; $first = $all[0]
  $apart = @($all | Where-Object { $_[2] -gt 4 -and $(if ($left) { $_[4] -gt $first[4] + 8 } else { $_[3] -lt $first[3] - 8 }) }); Check $name ($first[2] -gt 4 -and $apart.Count -eq 0 -and $all[-1][2] -le 4) "Windows+D: the panel goes the other way than its program in $($apart.Count) of $($all.Count) pictures, $($all[-1][2]) points of it stay"
  [L]::Begin(); WinD; Start-Sleep 2; [L]::End(); Told $name "Windows+D, back"
  $q = [L]::Where([L]::FindWindowW($nul, "Panel")); Check $name (($q -join " ") -eq ($p -join " ")) "the panel is where it was: $p, then $q"
  $theirs = @(); foreach ($wait in 350, 430, 480, 520, 560, 620, 700, 800) {
    WinD; Start-Sleep -Milliseconds $wait; Key 0x5B; Start-Sleep -Milliseconds 90; Key 0x5B 1; Start-Sleep -Milliseconds 1100; $f = (Get-Process -Id ([L]::Front()) -ErrorAction SilentlyContinue).ProcessName; if ($f -match "StartMenu|SearchHost|ShellExperience") { $theirs += "$wait ms: $f" }
    Key 0x1B; Key 0x1B 1; Start-Sleep -Milliseconds 700; $c = [L]::Where([L]::FindWindowW($nul, "Drawer")); if ($c[0] -lt -9000) { WinD; Start-Sleep -Milliseconds 1500 } }
  Check $name ($theirs.Count -eq 0) "the Windows key right after Windows+D opened Windows' own Start $($theirs.Count) of 8 times $($theirs -join ', ')"
  $own | ForEach-Object { Stop-Process $_.Id -Force -ErrorAction SilentlyContinue }; [L]::PostMessageW([L]::FindWindowW("Dockt", $nul), 0x10, $none, $none) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force
}
"$fails failed"; if ($fails) { exit 1 }
