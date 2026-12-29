# An empty window of another program lies over both screens, as overlays do: nobody sees it, but its live picture is black.
# Windows are carried about and put aside over it on two screens of 1920x1080, as Bashar has them: nothing may turn black,
# and the windows come back in the order they had.
param([string]$Exe = ".\Dockt.exe", [string]$Old = "", [string[]]$Kinds = @("part", "glass", "unset"))
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class L {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  public delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int s);
  public static int[] Seen(IntPtr h) { R r; DwmGetWindowAttribute(h, 9, out r, 16); return new int[] { r.l, r.t, r.r, r.b }; }
  // The letters of the test's windows, the front one first.
  public static string Order() { var o = ""; EnumWindows((h, l) => { var s = new StringBuilder(99); GetWindowTextW(h, s, 99); var n = s.ToString(); if (n.StartsWith("Window ") && n.Length == 8) o += n[7]; return true; }, IntPtr.Zero); return o; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, byte[] m, IntPtr h, uint f, IntPtr l);
  public static int Size(string d, int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsExW(d, m, IntPtr.Zero, 1, IntPtr.Zero); }
  public static int Black(IntPtr scan, int stride, int w, int h) { int n = 0; for (int y = 40; y < h - 90; y += 12) for (int x = 4; x < w - 4; x += 12) { int c = Marshal.ReadInt32(scan, y * stride + x * 4) & 0xFFFFFF; if (((c >> 16) & 255) < 14 && ((c >> 8) & 255) < 14 && (c & 255) < 14) n++; } return n; }
}
"@
[L]::SetProcessDPIAware() | Out-Null
. "$PSScriptRoot\second.ps1"
"sizes: $([L]::Size($other.DeviceName, 1920, 1080)) $([L]::Size([Windows.Forms.Screen]::PrimaryScreen.DeviceName, 1920, 1080))"; Start-Sleep 4
$code = [Windows.Forms.Screen].GetField("s_screens", "NonPublic,Static"); if ($code) { $code.SetValue($null, $null) }
$whole = [Windows.Forms.SystemInformation]::VirtualScreen; "both $whole"; $one = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
$paper = New-Object Drawing.Bitmap 1920, 1080; $g = [Drawing.Graphics]::FromImage($paper); $g.Clear([Drawing.Color]::Salmon); $g.Dispose(); $paper.Save("$PWD\salmon.bmp", [Drawing.Imaging.ImageFormat]::Bmp); [L]::SystemParametersInfoW(20, 0, "$PWD\salmon.bmp", 3) | Out-Null
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
$shot = New-Object Drawing.Bitmap $whole.Width, $whole.Height, ([Drawing.Imaging.PixelFormat]::Format32bppRgb); $pen = [Drawing.Graphics]::FromImage($shot); $area = New-Object Drawing.Rectangle 0, 0, $whole.Width, $whole.Height
function Black { $pen.CopyFromScreen($whole.Left, $whole.Top, 0, 0, $shot.Size); $d = $shot.LockBits($area, 1, $shot.PixelFormat); $n = [L]::Black($d.Scan0, $d.Stride, $whole.Width, $whole.Height); $shot.UnlockBits($d); $n }
function Say($name, $p) { $s = New-Object Drawing.Bitmap $p, 1600, ([int](1600 * $p.Height / $p.Width)); $m = New-Object IO.MemoryStream; $s.Save($m, $jpeg, $null); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace "(.{40})", '$1.'); $s.Dispose() }
$script:kept = $null; $script:looks = 0; $script:bad = 0; $script:most = 0; $script:rest = 0
function Begin { $script:rest = Black; $script:looks = 0; $script:bad = 0; $script:most = -1; if ($script:kept) { $script:kept.Dispose(); $script:kept = $null } }
function See { $n = Black; $script:looks++; if ($n -gt $script:rest + 150) { $script:bad++ }; if ($n -gt $script:most) { $script:most = $n; if ($script:kept) { $script:kept.Dispose() }; $script:kept = $shot.Clone() } }
function For-A($ms) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { See } }
$fails = 0
function Tell($turn, $what) { $line = "$turn, ${what}: black in $bad of $looks looks, most $most, at rest $rest"; if ($bad -eq 0 -and $looks -gt 5) { "ok      $line" } elseif ($turn -like "now*") { "FAILED  $line"; $script:fails++ } else { "        $line" }; if ($bad) { Say ("$turn $what" -replace '\W+', '-') $kept } }
function Find($n) { [L]::FindWindowW([NullString]::Value, "Window $n") }
function Program($code) { Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes("Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $code"))) -PassThru }
function Open($name, $x, $y, $colour) { Program "`$f = New-Object Windows.Forms.Form; `$f.Text = 'Window $name'; `$f.StartPosition = 'Manual'; `$f.Bounds = New-Object Drawing.Rectangle $x, $y, 700, 560; `$f.BackColor = 'BACK'; [void]`$f.ShowDialog()".Replace("BACK", $colour) | Out-Null; foreach ($n in 1..80) { if ((Find $name) -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 } }
# The empty window: wholly see-through (clear), or with one colour that is a hole, and it is all in that colour (hole).
function Veil($kind) { $how = @{ clear = "`$f.Opacity = 0"; hole = "`$f.BackColor = 'Black'; `$f.TransparencyKey = 'Black'"; part = "`$f.BackColor = 'Black'; `$f.Region = New-Object Drawing.Region (New-Object Drawing.Rectangle 0, 0, 1, 1)"
    glass = "`$f.BackColor = 'Black'; `$f.Add_Shown({ [V]::Glass(`$f.Handle) })"; unset = "`$f.BackColor = 'Black'; `$f.Add_Shown({ [V]::Unset(`$f.Handle) })" }[$kind]
  $more = 'Add-Type ''using System; using System.Runtime.InteropServices; public static class V { [StructLayout(LayoutKind.Sequential)] public struct M { public int a, b, c, d; } [DllImport("dwmapi.dll")] static extern int DwmExtendFrameIntoClientArea(IntPtr h, ref M m); [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr h, int i); [DllImport("user32.dll")] static extern int SetWindowLongW(IntPtr h, int i, int v); public static void Glass(IntPtr h) { var m = new M(); m.a = m.b = m.c = m.d = -1; DwmExtendFrameIntoClientArea(h, ref m); SetWindowLongW(h, -20, GetWindowLongW(h, -20) | 0x20 | 0x80000); } public static void Unset(IntPtr h) { SetWindowLongW(h, -20, GetWindowLongW(h, -20) | 0x80000); } }''; '
  Program "$more`$f = New-Object Windows.Forms.Form; `$f.Text = 'Veil'; `$f.FormBorderStyle = 'None'; `$f.ShowInTaskbar = `$false; `$f.StartPosition = 'Manual'; `$f.Bounds = New-Object Drawing.Rectangle $($whole.Left), $($whole.Top), $($whole.Width), $($whole.Height); $how; [void]`$f.ShowDialog()" }
function WinD { [L]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); [L]::keybd_event(0x44, 0, 0, [UIntPtr]::Zero); [L]::keybd_event(0x44, 0, 2, [UIntPtr]::Zero); [L]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero) }
function Front($n) { [L]::SetForegroundWindow((Find $n)) | Out-Null; [L]::SetWindowPos((Find $n), [IntPtr]-1, 0, 0, 0, 0, 19) | Out-Null; [L]::SetWindowPos((Find $n), [IntPtr]-2, 0, 0, 0, 0, 19) | Out-Null; Start-Sleep -Milliseconds 300 }
Open "A" 80 90 "Teal"; Open "B" 200 180 "Maroon"; Open "C" 320 270 "Navy"; Open "D" ($one.Width + 200) 120 "Olive"; Open "E" ($one.Width + 400) 240 "Purple"
$env:KASHKOOL_STYLE = "$PWD\veil-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; New-Item -ItemType Directory -Force $env:KASHKOOL_STYLE | Out-Null
foreach ($kind in $Kinds) {
  $veil = Veil $kind; Start-Sleep 5; $h = [L]::FindWindowW([NullString]::Value, "Veil")
  foreach ($turn in @(@($Old, "before"), @($Exe, "now")) | Where-Object { $_[0] }) {
    foreach ($tiles in 0, 1) {
      $env:DOCKT_FOLDER = "$PWD\veil-$($turn[1])$tiles"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
      [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Windows`r`ndark=1`r`ndock=1`r`ntiling=$tiles`r`nlayout=0`r`ntile_used=1`r`ncursors=0`r`n"); Start-Process $turn[0]; Start-Sleep 8
      foreach ($n in "E", "D", "C", "B", "A") { Front $n }; [L]::SetWindowPos($h, [IntPtr]::Zero, 0, 0, 0, 0, 19) | Out-Null; [L]::SetCursorPos(900, 1000) | Out-Null; Start-Sleep 1
      if ($tiles) {
        foreach ($n in 1..2) {
          $r = [L]::Seen((Find "A")); $x = ($r[0] + $r[2]) / 2; $y = $r[1] + 12; $tx = if ($n -eq 2) { $one.Width * 1.4 } elseif ($x -lt $one.Width / 2) { $one.Width * 0.72 } else { $one.Width * 0.28 }
          Begin; [L]::SetCursorPos([int]$x, [int]$y) | Out-Null; Start-Sleep -Milliseconds 200; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); foreach ($k in 1..16) { [L]::SetCursorPos([int]($x + ($tx - $x) * $k / 16), [int]($y + 160 * $k / 16)) | Out-Null; See }; [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); For-A 1200
          Tell $turn[1] "$kind, carried $n"
        }
      } else {
        foreach ($n in 1..2) {
          $order = [L]::Order(); Begin; WinD; For-A 1100; Tell $turn[1] "$kind, put aside $n"; Start-Sleep 1; Begin; WinD; For-A 1300; Tell $turn[1] "$kind, and back $n"; Start-Sleep 1; $after = [L]::Order()
          if ($after -eq $order) { "ok      $($turn[1]), $kind ${n}: in the same order, $after" } elseif ($turn[1] -eq "now") { "FAILED  now, $kind ${n}: they were $order and are $after"; $fails++ } else { "        before, $kind ${n}: they were $order and are $after" }
        }
      }
      [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force
    }
  }
  Begin; Say "at-rest-$kind" $shot; Stop-Process $veil.Id -Force; Start-Sleep 1
}
"$fails failed"; if ($fails) { exit 1 }
