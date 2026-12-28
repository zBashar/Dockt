# Looks what Windows itself brings up: which windows, of which program, when and where. Changes nothing for good.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @"
using System; using System.Text; using System.Threading; using System.Diagnostics; using System.Collections.Concurrent; using System.Runtime.InteropServices;
public static class P {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] struct M { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; public uint p; }
  delegate void E(IntPtr k, uint e, IntPtr h, int o, int c, uint t, uint ms);
  [DllImport("user32.dll")] static extern IntPtr SetWinEventHook(uint a, uint b, IntPtr m, E f, uint p, uint t, uint g);
  [DllImport("user32.dll")] static extern int GetMessageW(out M m, IntPtr h, uint a, uint b);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr h, int i);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int s);
  // Do Not Disturb, as Windows keeps it for the session: on for a fresh server, off on most PCs.
  [DllImport("ntdll.dll")] static extern int NtUpdateWnfStateData(ref ulong n, ref uint d, int l, IntPtr t, IntPtr s, uint m, uint c);
  public static int Disturb(uint how) { ulong n = 0x0D83063EA3BF1C75; return NtUpdateWnfStateData(ref n, ref how, 4, IntPtr.Zero, IntPtr.Zero, 0, 0); }
  public static ConcurrentQueue<string> Log = new ConcurrentQueue<string>(); public static Stopwatch W = Stopwatch.StartNew(); static E keep;
  // 0 only looks; 1 moves the banner of a notification off the screen; 2 hides the volume note; 
  public static int Do = 0; public static IntPtr Toast, Osd;
  public static string About(IntPtr h) {
    var c = new StringBuilder(200); var t = new StringBuilder(200); GetClassNameW(h, c, 200); GetWindowTextW(h, t, 200); R r; GetWindowRect(h, out r); uint p; GetWindowThreadProcessId(h, out p); int cl; DwmGetWindowAttribute(h, 14, out cl, 4);
    string n = "?"; try { n = Process.GetProcessById((int)p).ProcessName; } catch { }
    return string.Format("{0:x} {1} [{2}] '{3}' {4},{5},{6},{7} ex {8:x} seen {9} cloaked {10}", h.ToInt64(), n, c, t, r.l, r.t, r.r, r.b, GetWindowLongW(h, -20), IsWindowVisible(h) ? 1 : 0, cl);
  }
  public static void Start() {
    var th = new Thread(() => {
      keep = (k, e, h, o, c, t, ms) => {
        if (o != 0 || c != 0 || GetAncestor(h, 2) != h) return;
        string name = e == 0x8000 ? "create" : e == 0x8001 ? "destroy" : e == 0x8002 ? "show" : e == 0x8003 ? "hide" : e == 0x800B ? "move" : e == 0x8017 ? "cloak" : e == 0x8018 ? "uncloak" : e == 3 ? "front" : null; if (name == null) return;
        string a = About(h);
        if (a.Contains("ConsoleWindowClass") || a.Contains("tooltips_class") || a.Contains("[IME]") || a.Contains("MSCTFIME")) return;
        if (a.Contains("New notification")) { Toast = h; if ((Do & 1) == 1 && (name == "uncloak" || name == "show" || name == "move")) { R r; GetWindowRect(h, out r); if (r.l > -9000) a += " -> moved " + SetWindowPos(h, IntPtr.Zero, -10000, r.t, 0, 0, 0x15); } }
        if ((Do & 2) == 2 && Osd == h && name != "hide") a += " -> hidden " + ShowWindow(h, 0);
        Log.Enqueue(string.Format("{0,7} {1,-8} {2}", W.ElapsedMilliseconds, name, a));
      };
      SetWinEventHook(3, 3, IntPtr.Zero, keep, 0, 0, 0); SetWinEventHook(0x8000, 0x8018, IntPtr.Zero, keep, 0, 0, 0);
      M m; while (GetMessageW(out m, IntPtr.Zero, 0, 0) > 0) { }
    }); th.IsBackground = true; th.Start();
  }
  // The notifications Windows keeps, with what they say of themselves.
  [DllImport("winsqlite3.dll")] static extern int sqlite3_open_v2(byte[] f, out IntPtr db, int flags, IntPtr v);
  [DllImport("winsqlite3.dll")] static extern int sqlite3_prepare_v2(IntPtr db, byte[] q, int n, out IntPtr s, IntPtr t);
  [DllImport("winsqlite3.dll")] static extern int sqlite3_step(IntPtr s);
  [DllImport("winsqlite3.dll")] static extern int sqlite3_column_count(IntPtr s);
  [DllImport("winsqlite3.dll")] static extern IntPtr sqlite3_column_blob(IntPtr s, int i);
  [DllImport("winsqlite3.dll")] static extern int sqlite3_column_bytes(IntPtr s, int i);
  [DllImport("winsqlite3.dll")] static extern IntPtr sqlite3_errmsg(IntPtr db);
  [DllImport("winsqlite3.dll")] static extern int sqlite3_close(IntPtr db);
  public static string Query(string file, string q) {
    IntPtr db, s; var o = new StringBuilder(); int e = sqlite3_open_v2(Encoding.UTF8.GetBytes(file + "\0"), out db, 1, IntPtr.Zero); if (e != 0) return "open " + e;
    e = sqlite3_prepare_v2(db, Encoding.UTF8.GetBytes(q + "\0"), -1, out s, IntPtr.Zero); if (e != 0) return "prepare " + e + " " + Marshal.PtrToStringAnsi(sqlite3_errmsg(db));
    while (sqlite3_step(s) == 100) { for (int i = 0; i < sqlite3_column_count(s); i++) { var p = sqlite3_column_blob(s, i); int n = sqlite3_column_bytes(s, i); var b = new byte[n]; if (n > 0) Marshal.Copy(p, b, 0, n); o.Append(Encoding.UTF8.GetString(b)).Append(" | "); } o.Append("\n"); }
    sqlite3_close(db); return o.ToString();
  }
}
"@
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Picture($name) {
  $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object Drawing.Bitmap $s.Width, $s.Height
  $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose()
  $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg); $b.Dispose(); "LOOK $name " + [Convert]::ToBase64String($m.ToArray())
}
function Key($k, $up = $false) { [P]::keybd_event($k, 0, $(if ($up) { 2 } else { 0 }), [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 }
function Tap($k) { Key $k; Key $k $true }
function With($k) { Key 0x5B; Tap $k; Key 0x5B $true }
function Told($what) { "==== $what (at $([P]::W.ElapsedMilliseconds))"; $x = $null; while ([P]::Log.TryDequeue([ref]$x)) { $x } }
function Tree($h, $what) {
  "---- parts of $what"
  try { $root = [Windows.Automation.AutomationElement]::FromHandle($h)
    foreach ($e in $root.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)) { "     $($e.Current.ControlType.ProgrammaticName) '$($e.Current.Name)' id '$($e.Current.AutomationId)' $(($e.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName }) -join ' ')" }
  } catch { "     $_" }
}
# Writes into the reply field of the banner and presses its first button, without the mouse.
function Press-Banner($h) {
  try { $root = [Windows.Automation.AutomationElement]::FromHandle($h); $all = $root.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    $edit = @($all | Where-Object { $_.Current.ControlType -eq [Windows.Automation.ControlType]::Edit })[0]; $button = @($all | Where-Object { $_.Current.Name -eq "Send" })[0]
    if ($edit) { $edit.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue("yes, four") }; Start-Sleep -Milliseconds 300
    $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); "pressed Send"
  } catch { "press: $_" }
}
$send = @'
$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; $null = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
$x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml('<toast launch="open=1"><visual><binding template="ToastGeneric"><text>TITLE</text><text>Are we still on for four?</text></binding></visual><actions><input id="answer" type="text" placeHolderContent="Reply"/><action content="Send" arguments="send" hint-inputId="answer"/><action content="Later" arguments="https://example.com/later" activationType="protocol"/></actions></toast>')
$t = [Windows.UI.Notifications.ToastNotification]::new($x)
$n = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'); "setting $($n.Setting)"; $n.Show($t)
$null = Register-ObjectEvent -InputObject $t -EventName Activated -SourceIdentifier went -ErrorAction SilentlyContinue
$e = Wait-Event -SourceIdentifier went -Timeout 12; "TITLE answered: $($e.SourceArgs[1].Arguments) $(($e.SourceArgs[1].UserInput | Out-String).Trim())" | Add-Content "$env:TEMP\went.txt"
'@
function Send($title) { $c = $send -replace "TITLE", $title; Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($c))) }
"$([Environment]::OSVersion.Version)"; Get-Process explorer, ShellExperienceHost, ShellHost, StartMenuExperienceHost -ErrorAction SilentlyContinue | Select-Object Name, Id | Out-String
# A fresh Windows 11 asks its first questions over everything: answered, so that the desktop is there. (A machine of GitHub's that is thrown away.)
$h = @(Get-Process WWAHost, CloudExperienceHost*, UserOOBEBroker -ErrorAction SilentlyContinue); "first questions: $($h.Name -join ' ')"
if ($h) { foreach ($n in 1..5) { Tap 0x0D; Start-Sleep 3 }; Picture "first-questions"; Get-Process WWAHost, UserOOBEBroker -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 5 }
[P]::Start(); Start-Sleep 1; Told "start" | Out-Null
Tap 0xAF; Start-Sleep -Milliseconds 700; Picture "volume"; Start-Sleep 3; Told "volume up"
Tap 0xAD; Start-Sleep 3; Tap 0xAD; Start-Sleep 3; Told "mute"
Tap 0xB3; Start-Sleep 3; Told "play"
With 0x50; Start-Sleep 1; Picture "project"; Tap 0x1B; Start-Sleep 1; Told "Windows+P"
With 0x20; Start-Sleep 1; Picture "language"; Start-Sleep 1; Told "Windows+Space"
foreach ($k in @(0x4E, "N"), @(0x41, "A"), @(0x4B, "K"), @(0x58, "X"), @(0x57, "W"), @(0x48, "H"), @(0xBE, "dot"), @(0x5A, "Z"), @(0x47, "G"), @(0x43, "C")) { With $k[0]; Start-Sleep 2; Picture "win-$($k[1])"; Tap 0x1B; Start-Sleep 1; Told "Windows+$($k[1])" }
Tap 0x14; Start-Sleep 1; Tap 0x14; Start-Sleep 1; Told "caps lock"
# Do Not Disturb is on in the first hour of a new Windows: switched off where a person does it, in the notification panel.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
function Quiet-Off {
  With 0x4E; Start-Sleep 3
  $all = [Windows.Automation.AutomationElement]::RootElement.FindAll([Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ClassName -eq "Windows.UI.Core.CoreWindow" -and (Get-Process -Id $_.Current.ProcessId).Name -eq "ShellExperienceHost" }
  $buttons = @($all | ForEach-Object { $_.FindAll([Windows.Automation.TreeScope]::Descendants, (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::Button))) })
  $b = @($buttons | Where-Object { $_.Current.Name -match "disturb" })[0]
  if ($b) { $p = $null; if ($b.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$p)) { $was = $p.Current.ToggleState; if ("$was" -eq "On") { $p.Toggle() }; Start-Sleep 1; "quiet: '$($b.Current.Name)' was $was, is $($p.Current.ToggleState)" } elseif ($b.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$p)) { $p.Invoke(); "quiet: pressed '$($b.Current.Name)'" } }
  else { "quiet: no button among $(($buttons | ForEach-Object { "$($_.Current.Name) [$($_.Current.AutomationId)]" }) -join ', ')" }
  Start-Sleep 1; Tap 0x1B; Start-Sleep 1
}
Quiet-Off; Send "First"; Start-Sleep 5; Picture "toast"; if ([P]::Toast -ne [IntPtr]::Zero) { Tree ([P]::Toast) "the banner" }; Start-Sleep 8; Told "a notification"
[P]::Do = 1
Send "Second"; Start-Sleep 5; Picture "toast-moved"; if ([P]::Toast -ne [IntPtr]::Zero) { Tree ([P]::Toast) "the banner, moved away"; Press-Banner ([P]::Toast) }; Start-Sleep 8; Get-Content "$env:TEMP\went.txt" -ErrorAction SilentlyContinue; Told "a notification, its banner moved away"
Send "Third"; Start-Sleep 1; Send "Fourth"; Start-Sleep 12; Told "two at once, moved away"
[P]::Do = 0
$db = "$env:LOCALAPPDATA\Microsoft\Windows\Notifications\wpndatabase.db"; Get-ChildItem (Split-Path $db) | Select-Object Name, Length | Out-String
[P]::Query($db, "select name, sql from sqlite_master where type='table'")
[P]::Query($db, "select n.Id, n.Type, h.PrimaryId, h.HandlerType, n.ArrivalTime, n.ExpiryTime, n.Tag, substr(n.Payload,1,700) from Notification n join NotificationHandler h on h.RecordId = n.HandlerId order by n.Id desc limit 12")
[P]::Query($db, "select PrimaryId, WNSId, HandlerType, WNFEventName from NotificationHandler limit 60")
$env:DOCKT_FOLDER = "$PWD\own-probe"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
$c = "HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener"
Get-ItemProperty $c -ErrorAction SilentlyContinue | Out-String; Get-ChildItem $c -Recurse -ErrorAction SilentlyContinue | Out-String
Start-Process $Exe "--notes" -Wait; Get-Content "$env:DOCKT_FOLDER\notes.txt"
"---- programs that can be called back"; Get-ChildItem "HKCU:\Software\Classes\AppUserModelId", "HKLM:\Software\Classes\AppUserModelId" -ErrorAction SilentlyContinue | ForEach-Object { "$($_.PSChildName) $((Get-ItemProperty $_.PSPath).CustomActivator)" }
exit 0
