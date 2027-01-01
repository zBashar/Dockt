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
Start-Sleep 12
Say "shell value: $((Get-ItemProperty 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon').Shell)"
Say "shell window: $([W]::GetShellWindow()) class '$([W]::Cls([W]::GetShellWindow()))'"
Say "Progman $(Is Progman), Shell_TrayWnd $(Is Shell_TrayWnd), Dockt $(Is Dockt), DocktNotch $(Is DocktNotch)"
Say "processes: $(Procs)"
Say "windows seen:"; Say ([W]::All($false))
Shot "1-signed-in"
Say "a sign by the clock can be put up: $([W]::Sign())"
Start-Process notepad; Start-Sleep 4
Say "notepad opens: $(Is Notepad)"
Shot "2-notepad"
Start-Process "ms-settings:"; Start-Sleep 15
Say "after ms-settings: ApplicationFrameWindow $(Is ApplicationFrameWindow), processes: $(Procs)"
Say ([W]::All($false)); Shot "3-settings"
Start-Process explorer.exe; Start-Sleep 10
Say "after explorer.exe: CabinetWClass $(Is CabinetWClass), Shell_TrayWnd $(Is Shell_TrayWnd), Progman $(Is Progman), shell window '$([W]::Cls([W]::GetShellWindow()))'"
Say ([W]::All($false)); Shot "4-explorer"
Start-Process "ms-settings:"; Start-Sleep 12
Say "ms-settings with an explorer.exe there: ApplicationFrameWindow $(Is ApplicationFrameWindow)"
Shot "5-settings-again"
# The way back: the value is taken away and Windows' own desktop is started.
Remove-ItemProperty "HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" Shell
Get-Process explorer -ErrorAction SilentlyContinue | Where-Object SessionId -eq (Get-Process -Id $PID).SessionId | Stop-Process -Force
Start-Sleep 2; Start-Process explorer.exe; Start-Sleep 15
Say "the way back: Shell_TrayWnd $(Is Shell_TrayWnd), Progman $(Is Progman), shell window '$([W]::Cls([W]::GetShellWindow()))'"
Say "processes: $(Procs)"
Shot "6-way-back"
Start-Process "ms-settings:"; Start-Sleep 12
Say "ms-settings with Windows' desktop back: ApplicationFrameWindow $(Is ApplicationFrameWindow)"
Shot "7-settings-back"
"done" | Set-Content C:\shell\probe.txt
