# Runs inside the session of the person whose shell is Dockt, started by a task at the sign-in. Writes down what is
# there without Windows' own desktop, and tries what could break.
$ErrorActionPreference = "Continue"
$log = "C:\shell\probe.log"
function Say($t) { $t | Add-Content $log }
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms @'
using System; using System.Text; using System.Runtime.InteropServices; using System.Collections.Generic; using System.Diagnostics;
public class W {
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint id);
  [DllImport("user32.dll")] public static extern IntPtr GetShellWindow();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [StructLayout(LayoutKind.Sequential)] struct RECT { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct NID { public int cb; public IntPtr hwnd; public int id; public int flags; public int msg; public IntPtr icon;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string tip; public int state, mask; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string info; public int version;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string title; public int infoFlags; public Guid guid; public IntPtr balloon; }
  [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern bool Shell_NotifyIconW(int what, ref NID n);
  public static bool Is(string c) { return FindWindowW(c, null) != IntPtr.Zero; }
  public static bool Seen(string c) { var h = FindWindowW(c, null); return h != IntPtr.Zero && IsWindowVisible(h); }
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int how);
  public static void Show(string c, int how) { ShowWindow(FindWindowW(c, null), how); }
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int n);
  [DllImport("user32.dll")] static extern bool SystemParametersInfoW(int what, int n, out RECT r, int how);
  // Asked of Windows each time: what .NET says about the screen is what it was when first asked.
  public static string Room() { RECT r; SystemParametersInfoW(48, 0, out r, 0); return r.l + "," + r.t + " to " + r.r + "," + r.b; }
  public static int Pid(IntPtr h) { uint id; GetWindowThreadProcessId(h, out id); return (int)id; }
  public static int PidOf(string c) { return Pid(FindWindowW(c, null)); }
  public static string Owner(IntPtr h) { try { return Process.GetProcessById(Pid(h)).ProcessName; } catch { return "?"; } }
  public static string Place(string c) { RECT r; GetWindowRect(FindWindowW(c, null), out r); return r.l + "," + r.t + " " + (r.r - r.l) + "x" + (r.b - r.t); }
  public static string Cls(IntPtr h) { var s = new StringBuilder(128); GetClassNameW(h, s, 128); return s.ToString(); }
  public static string All(bool hidden) {
    var o = new StringBuilder();
    EnumWindows((h, l) => { bool v = IsWindowVisible(h); if (!v && !hidden) return true; var t = new StringBuilder(128); GetWindowTextW(h, t, 128); uint id; GetWindowThreadProcessId(h, out id); string p = "?"; try { p = Process.GetProcessById((int)id).ProcessName; } catch { }
      RECT r; GetWindowRect(h, out r); o.AppendLine(String.Format("  {0} {1,-18} {2,-44} {3},{4} {5}x{6} '{7}'", v ? "seen  " : "hidden", p, Cls(h), r.l, r.t, r.r - r.l, r.b - r.t, t)); return true; }, IntPtr.Zero);
    return o.ToString();
  }
  public static bool Sign() { var f = new System.Windows.Forms.Form(); var n = new NID(); n.cb = Marshal.SizeOf(typeof(NID)); n.hwnd = f.Handle; n.id = 7; n.flags = 7; n.msg = 0x8001; n.icon = System.Drawing.SystemIcons.Application.Handle; n.tip = "probe"; return Shell_NotifyIconW(0, ref n); }
}
'@
function Shot($name) {
  $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object Drawing.Bitmap $s.Width, $s.Height
  [Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("C:\shell\$name.jpg", [Drawing.Imaging.ImageFormat]::Jpeg)
}
function Procs { $me = (Get-Process -Id $PID).SessionId; (Get-Process | Where-Object SessionId -eq $me | Sort-Object StartTime | ForEach-Object { $_.ProcessName }) -join " " }
function Is($class) { [W]::Is($class) }
$phase = (Get-Content C:\shell\phase.txt -ErrorAction SilentlyContinue | Select-Object -First 1)
function State($when) {
  $d = [W]::GetShellWindow()
  Say "$when`: desktop '$([W]::Cls($d))' of $([W]::Owner($d)); taskbar window of $([W]::Owner([W]::FindWindowW('Shell_TrayWnd', [NullString]::Value))), seen $([W]::Seen('Shell_TrayWnd')); Dockt $([W]::Is('Dockt')); room for windows $([W]::Room()); started with Windows: $(@(Get-Content C:\shell\ran.txt -ErrorAction SilentlyContinue).Count) of 2"
}
Say "==== phase $phase"
Start-Sleep 12
State "signed in"
Say "processes: $(Procs)"
Say ([W]::All($false)); Shot "$phase-1-signed-in"
if ($phase -eq "1") {
  Say "a sign by the clock can be put up: $([W]::Sign())"
  Start-Process notepad; Start-Sleep 4
  [W]::Show("Notepad", 3); Start-Sleep 2
  Say "notepad at its largest: $([W]::Place('Notepad'))"; Shot "1-2-notepad-large"
  [W]::Show("Notepad", 6); Start-Sleep 2
  Say "notepad made small: $([W]::Place('Notepad')), arrangement $([W]::GetSystemMetrics(56))"; Shot "1-3-notepad-small"
  [W]::Show("Notepad", 9)
  Start-Process explorer.exe; Start-Sleep 8
  State "after explorer.exe (a folder is meant)"
  Say "a folder window: $([W]::Is('CabinetWClass'))"; Shot "1-4-folder"
  Start-Process "ms-settings:display"
  foreach ($t in 1..60) { if ([W]::Is('ApplicationFrameWindow')) { Say "Settings has its frame after $($t / 2) s"; break }; Start-Sleep -Milliseconds 500 }
  Start-Sleep 15
  State "after Settings"
  Say "what started with Windows: $((Get-Content C:\shell\ran.txt) -join ', ')"
  Say "Settings in a frame: $([W]::Is('ApplicationFrameWindow'))"
  Say ([W]::All($false)); Shot "1-5-settings"
  Start-Sleep 20; State "a while later"; Shot "1-6-later"
  Say "processes: $(Procs)"
}
if ($phase -eq "2") {
  # Dockt ends without a word: Windows' own desktop has to come.
  Stop-Process -Id ([W]::PidOf("Dockt")) -Force
  Start-Sleep 20
  # Windows starts its desktop program again by itself, and Dockt is the desktop as before.
  State "after Dockt was ended"; Shot "2-2-ended"
  Say "processes: $(Procs)"
}
if ($phase -eq "3") {
  # Dockt did not stay up twice before: Windows' own desktop is started in its place.
  Start-Sleep 30
  State "after two failed starts"; Shot "3-2-failed"
  # For comparing: Settings beside Windows' own desktop.
  Start-Process "ms-settings:display"; Start-Sleep 20; Shot "3-3-settings"
  Say "processes: $(Procs)"
}
if ($phase -eq "4") {
  # Dockt is removed while it is the desktop: Windows' own has to come, now and at the next sign-in.
  Start-Process "$env:ProgramFiles\Dockt\Uninstall.exe" "/quiet"
  Start-Sleep 40
  State "after removing Dockt"; Shot "4-2-removed"
  Say "shell value: '$((Get-ItemProperty 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon').Shell)', Dockt's files there: $(Test-Path "$env:ProgramFiles\Dockt\Dockt.exe")"
  Say "processes: $(Procs)"
  # The installer's window at a first installing, with its three boxes.
  Start-Process C:\shell\Dockt-Setup.exe; Start-Sleep 6; Shot "4-3-installer"
  $env:SETUP_LANGUAGE = "ar"; Get-Process Dockt-Setup -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Process C:\shell\Dockt-Setup.exe; Start-Sleep 6; Shot "4-4-installer-arabic"
  Get-Process Dockt-Setup -ErrorAction SilentlyContinue | Stop-Process -Force
}
"done" | Set-Content C:\shell\probe.txt
