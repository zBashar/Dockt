# Programs that live only as a sign by Windows' clock: a press on them in the list of the background apps opens their own
# panel, by the notch, and it stays; a right press brings their own menu. One in the old manner, one in the new, one that
# opens only after two presses, one without any sign, all closing their panel as soon as it loses the keyboard, and
# Cloudflare WARP itself.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text; using System.Collections.Generic;
public static class L {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  public delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out int p);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int r, int s);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  public static int[] Where(IntPtr h) { R r; GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
  // The windows of a program that can be seen: "class|title|l|t|r|b".
  public static string[] Of(int[] ids) { var o = new List<string>(); EnumWindows((h, l) => { int p, c; GetWindowThreadProcessId(h, out p); if (Array.IndexOf(ids, p) >= 0 && IsWindowVisible(h)) { DwmGetWindowAttribute(h, 14, out c, 4); var w = Where(h); if (c == 0 && w[2] - w[0] > 60 && w[3] - w[1] > 40) { var s = new StringBuilder(99); GetClassNameW(h, s, 99); var t = new StringBuilder(99); GetWindowTextW(h, t, 99); o.Add(s + "|" + t + "|" + string.Join("|", w)); } } return true; }, IntPtr.Zero); return o.ToArray(); }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(byte[] m, uint f);
  public static int Size(int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsW(m, 0); }
}
"@
[L]::SetProcessDPIAware() | Out-Null; "size $([L]::Size(1920, 1080))"; Start-Sleep 2; $fails = 0; $none = [IntPtr]::Zero
[IO.File]::WriteAllText("$PWD\sign.cs", @'
using System; using System.Drawing; using System.IO; using System.Reflection; using System.Runtime.InteropServices; using System.Windows.Forms;
[assembly: AssemblyTitle("NAME")]
static class P {
  static byte[] load = new byte[400 << 20];
  static Form panel;
  static void Toggle() { if (panel.Visible) { panel.Hide(); return; } panel.Bounds = new Rectangle(Screen.PrimaryScreen.Bounds.Width - 340, Screen.PrimaryScreen.Bounds.Height - 480, 320, 420); panel.Show(); panel.Activate(); }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct N { public int size; public IntPtr window; public int id, flags, message; public IntPtr icon; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string tip; public int state, mask; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string info; public int version; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string title; public int kind; public Guid guid; public IntPtr balloon; }
  [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern bool Shell_NotifyIconW(int what, ref N n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int RegisterWindowMessageW(string s);
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  class New : Form {
    int back = RegisterWindowMessageW("TaskbarCreated"); ContextMenuStrip menu = new ContextMenuStrip();
    public New() { menu.Items.Add("Settings of NAME"); menu.Items.Add("Quit"); }
    public void Put() { var n = new N(); n.size = Marshal.SizeOf(typeof(N)); n.window = Handle; n.id = 5; n.flags = 7; n.message = 0x8001; n.icon = SystemIcons.Shield.Handle; n.tip = "NAME"; Shell_NotifyIconW(0, ref n); n.version = 4; Shell_NotifyIconW(4, ref n); }
    protected override void WndProc(ref Message m) { if (m.Msg == back) Put(); if (m.Msg == 0x8001) { int what = (int)(m.LParam.ToInt64() & 0xFFFF); if (what == 0x400) Toggle(); if (what == 0x7B) { SetForegroundWindow(Handle); menu.Show(Cursor.Position); } } base.WndProc(ref m); }
  }
  [STAThread] static void Main() {
    for (int i = 0; i < load.Length; i += 4096) load[i] = 1;
    panel = new Form { FormBorderStyle = FormBorderStyle.None, ShowInTaskbar = false, StartPosition = FormStartPosition.Manual, BackColor = Color.SteelBlue, Text = "Panel of NAME", TopMost = true };
    panel.Controls.Add(new Label { Text = "Panel of NAME", ForeColor = Color.White, Dock = DockStyle.Fill, TextAlign = ContentAlignment.MiddleCenter, Font = new Font("Segoe UI", 16) });
    panel.Deactivate += (s, e) => panel.Hide(); var h = panel.Handle; string name = "NAME";
    if (name == "New Sign") { var f = new New { ShowInTaskbar = false }; var x = f.Handle; f.Put(); Application.Run(); return; }
    if (name != "No Sign") { var i = new NotifyIcon { Icon = SystemIcons.Information, Text = "NAME", Visible = true, ContextMenu = new ContextMenu(new[] { new MenuItem("Settings of NAME"), new MenuItem("Quit") }) }; if (name == "Twice Sign") i.DoubleClick += (s, e) => { if (!panel.Visible) Toggle(); }; else i.MouseClick += (s, e) => { if (e.Button == MouseButtons.Left) Toggle(); }; }
    Application.Run();
  }
}
'@)
New-Item -ItemType Directory -Force "$PWD\signs" | Out-Null; $all = "Old Sign", "New Sign", "Twice Sign", "No Sign"
foreach ($n in $all) { [IO.File]::WriteAllText("$PWD\one.cs", [IO.File]::ReadAllText("$PWD\sign.cs").Replace("NAME", $n)); & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe "/out:$PWD\signs\$($n -replace ' ').exe" /r:System.Windows.Forms.dll /r:System.Drawing.dll "$PWD\one.cs"; explorer.exe "$PWD\signs\$($n -replace ' ').exe"; Start-Sleep 1 }
# Cloudflare WARP, only installed, never connected.
$warp = $null; try { curl.exe -sSL -m 120 -o warp.msi "https://1111-releases.cloudflareclient.com/win/latest"; "warp.msi $((Get-Item warp.msi).Length)"; $p = Start-Process msiexec "/i", "$PWD\warp.msi", "/qn" -PassThru; $p.WaitForExit(120000) | Out-Null; "installed: $($p.ExitCode)"; $warp = Get-ChildItem "$env:ProgramFiles\Cloudflare\Cloudflare WARP" -Filter "Cloudflare WARP.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1; if ($warp) { if (-not (Get-Process "Cloudflare WARP" -ErrorAction SilentlyContinue)) { Start-Process $warp.FullName }; Start-Sleep 12; $said = $warp.VersionInfo.FileDescription; "warp calls itself $said"; Get-Process "Cloudflare WARP" -ErrorAction SilentlyContinue | ForEach-Object { if ($_.MainWindowHandle -ne 0) { $_.CloseMainWindow() | Out-Null } }; Start-Sleep 3 } } catch { "$_" }
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Say($name) { $b = New-Object Drawing.Bitmap 1920, 1080; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $s = New-Object Drawing.Bitmap $b, 1280, 720; $m = New-Object IO.MemoryStream; $s.Save($m, $jpeg, $null); Write-Host ("LOOK $($name -replace '\W+', '-') " + ([Convert]::ToBase64String($m.ToArray()) -replace "(.{40})", '$1.')); $g.Dispose(); $b.Dispose(); $s.Dispose() }
function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
function Mouse($x, $y) { [L]::SetCursorPos($x, $y) | Out-Null; [L]::mouse_event(1, 1, 0, 0, $none); [L]::mouse_event(1, -1, 0, 0, $none) }
function Click($right) { if ($right) { [L]::mouse_event(8, 0, 0, 0, $none); [L]::mouse_event(16, 0, 0, 0, $none) } else { [L]::mouse_event(2, 0, 0, 0, $none); [L]::mouse_event(4, 0, 0, 0, $none) } }
function Escape { [L]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero); [L]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero) }
function Read-It($class, $file, $code) { $f = "$env:DOCKT_FOLDER\$file"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW([L]::FindWindowW($class, [NullString]::Value), $code, $none, $none) | Out-Null; foreach ($n in 1..30) { Start-Sleep -Milliseconds 60; if (Test-Path $f) { break } }; Get-Content $f -ErrorAction SilentlyContinue }
$env:DOCKT_FOLDER = "$PWD\signs-own"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "look=Liquid Glass`r`ndark=1`r`ndock=1`r`ncursors=0`r`n"); (New-Object -ComObject Shell.Application).MinimizeAll(); Mouse 300 700; Start-Process $Exe; Start-Sleep 10
# Opens the list and goes to a program in it. Its row, or nothing.
function Row($name) {
  Mouse 300 900; Start-Sleep -Milliseconds 1200; Mouse 960 14; Start-Sleep -Milliseconds 1800
  $z = (Read-It "DocktNotch" "notch.txt" 0x8069) -match "^zone .* Foot\(3\)$" | Select-Object -First 1; if (-not $z) { return }; $n = $z -split " "; Mouse ([int](([int]$n[1] + [int]$n[3]) / 2)) ([int](([int]$n[2] + [int]$n[4]) / 2)); Start-Sleep -Milliseconds 200; Click; Start-Sleep -Milliseconds 2200
  $s = Read-It "DocktSheet" "sheet.txt" 0x8052; $script:list = $s -match "^app "; $a = $s | Where-Object { $_ -match "^app (\d+) (\d) $([regex]::Escape($name))$" } | Select-Object -First 1; if (-not $a) { return }; $null = $a -match "^app (\d+) (\d)"; $i = $Matches[1]; $opens = $Matches[2]
  $at = [L]::Where([L]::FindWindowW("DocktSheet", [NullString]::Value)); $high = $at[3] - $at[1]
  foreach ($turn in 1..12) { $z = ($s -match "^zone App\($i\) ") -split " "; $push = [double](($s -match "^push ") -split " ")[1]; $y = [double]$z[3] - $push; if ($y -gt 60 -and $y -lt $high - 30) { return @([int]($at[0] + [double]$z[2] - 60), [int]($at[1] + $y), $opens) }; Mouse ($at[0] + 150) ($at[1] + 200); [L]::mouse_event(0x800, 0, 0, $(if ($y -gt $high - 30) { -120 } else { 120 }), $none); Start-Sleep -Milliseconds 400; $s = Read-It "DocktSheet" "sheet.txt" 0x8052 }
}
# A panel that is an ordinary window stays open, and an open program is not in the list: closed again.
function Shut($file) { Get-Process $file -ErrorAction SilentlyContinue | ForEach-Object { if ($_.MainWindowHandle -ne 0) { $_.CloseMainWindow() | Out-Null; Start-Sleep 1 } } }
function Of($file) { , [string[]][L]::Of([int[]]@(Get-Process $file -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })) }
$names = @(@("Old Sign", "OldSign"), @("New Sign", "NewSign"), @("Twice Sign", "TwiceSign")); if ($warp) { $names += , @($said, "Cloudflare WARP") }
foreach ($n in $names) {
  foreach ($round in 1, 2) {
    $r = Row $n[0]; if (-not $r) { Check $false "$($n[0]) is in the list"; $list; Say "list"; break }
    if ($round -eq 1) { Mouse $r[0] $r[1]; Start-Sleep -Milliseconds 400; Say "list $($n[0])"; if ($n[0] -eq "Old Sign") { $list } }
    Mouse $r[0] $r[1]; Start-Sleep -Milliseconds 200; $was = Of $n[1]; Click; Start-Sleep -Milliseconds 3500; $w = @((Of $n[1]) | Where-Object { $was -notcontains $_ }); Say "$($n[0]) $round"
    $p = if ($w.Count) { $w[0] -split "\|" } else { $null }; Get-Content "$env:DOCKT_FOLDER\tray.txt" -ErrorAction SilentlyContinue | ForEach-Object { "        $_" }
    Check ($p -and [int]$p[3] -lt 200 -and [Math]::Abs(([int]$p[2] + [int]$p[4]) / 2 - 960) -lt 30) "$($n[0]) ${round}: its own panel is open by the notch and stays: $($w -join '; ')"
    Mouse 300 900; Click; Start-Sleep -Milliseconds 900; if ($n[1] -like "Cloud*") { Shut $n[1] }
  }
  # A dialog of this PC comes up by itself now and then and closes every menu.
  Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  $r = Row $n[0]; if ($r) { Mouse $r[0] $r[1]; Start-Sleep -Milliseconds 200; $was = Of $n[1]; Click $true; Start-Sleep -Milliseconds 2600; $w = @((Of $n[1]) | Where-Object { $was -notcontains $_ }); Say "$($n[0]) menu"; Get-Content "$env:DOCKT_FOLDER\tray.txt" -ErrorAction SilentlyContinue | ForEach-Object { "        $_" }; if ($n[1] -like "Cloud*") { "        $($n[0]), a right press, before anybody has signed up there: $($w -join '; ')" } else { Check ($w.Count -gt 0) "$($n[0]): a right press brings its own menu: $($w -join '; ')" }; Escape; Start-Sleep -Milliseconds 600; Mouse 300 900; Click }
}
$r = Row "No Sign"; Check ($r -and $r[2] -eq "0") "a program with nothing to open does not look as if it had: $($r -join ' ')"
$tray = [L]::FindWindowW("Shell_TrayWnd", [NullString]::Value); $id = 0; Check ($tray -ne $none -and (Get-Process Dockt).MainWindowHandle -ne $tray) "Windows' own taskbar is where programs look for it"
[L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, $none, $none) | Out-Null; Start-Sleep 4; Check ([L]::IsWindowVisible([L]::FindWindowW("Shell_TrayWnd", [NullString]::Value))) "and it is back once Dockt has ended"
"$fails failed"; if ($fails) { exit 1 }
