# A hand that knows nothing: it moves, presses, pulls, turns the wheel and types on everything of Dockt's for a long time. Dockt
# may not stop, hang or grow. The same number gives the same hand. Then every file Dockt keeps is spoiled in many ways: it
# must start all the same.
param([string]$Exe = ".\Dockt.exe", [int]$Seed = 1, [int]$Minutes = 20)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Text; using System.Diagnostics; using System.Threading; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class M {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr o);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll")] static extern uint GetGuiResources(IntPtr p, uint what);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(long p); [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint how);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  delegate bool E(IntPtr h, IntPtr l); [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  static string Class(IntPtr h) { var c = new StringBuilder(99); GetClassNameW(h, c, 99); return c.ToString(); }
  public static List<string> Did = new List<string>(); static Random any; public static int Count;
  static void Say(string s) { Did.Add(s); if (Did.Count > 40) Did.RemoveAt(0); Count++; }
  public static void Begin(int seed) { any = new Random(seed); }
  public static bool Answers() { IntPtr o; var h = FindWindowW("Dockt", null); return h != IntPtr.Zero && SendMessageTimeoutW(h, 0, IntPtr.Zero, IntPtr.Zero, 2, 8000, out o) != IntPtr.Zero; }
  public static string Uses(Process p) { p.Refresh(); return p.WorkingSet64 / 1048576 + " MB seen, " + p.PrivateMemorySize64 / 1048576 + " MB own, " + p.HandleCount + " handles, " + GetGuiResources(p.Handle, 0) + " drawing, " + GetGuiResources(p.Handle, 1) + " windows, " + p.Threads.Count + " threads"; }
  static void Key(byte k, params byte[] held) { foreach (var h in held) keybd_event(h, 0, 0, UIntPtr.Zero); keybd_event(k, 0, 0, UIntPtr.Zero); keybd_event(k, 0, 2, UIntPtr.Zero); foreach (var h in held) keybd_event(h, 0, 2, UIntPtr.Zero); }
  static readonly byte[] Plain = { 0x25, 0x26, 0x27, 0x28, 0x09, 0x0D, 0x20, 0x08, 0x2E, 0x24, 0x23, 0x21, 0x22, 0x1B, 0x41, 0x44, 0x4E, 0x31, 0x35, 0xBE, 0xBB };
  // One thing the hand does. What is pressed must be Dockt's, or the desktop.
  public static void Once() {
    int w = GetSystemMetrics(0), h = GetSystemMetrics(1); int what = any.Next(100);
    if (what < 4) { Key(0x5B); Say("Windows key"); Thread.Sleep(any.Next(500)); return; }
    if (what < 7) { SetCursorPos(w / 2 + any.Next(-60, 60), any.Next(0, 24)); Say("to the notch"); Thread.Sleep(any.Next(900)); return; }
    if (what < 9) { SetCursorPos(w / 2 + any.Next(-300, 300), h - any.Next(4, 50)); Say("to the dock"); Thread.Sleep(any.Next(500)); return; }
    if (what < 11) { int[] pages = { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20 }; int n = pages[any.Next(pages.Length)]; PostMessageW(FindWindowW("DocktEdit", null), 0x803C, (IntPtr)n, IntPtr.Zero); Say("settings " + n); Thread.Sleep(300); return; }
    if (what < 12) { PostMessageW(FindWindowW("Dockt", null), 0x800B, IntPtr.Zero, IntPtr.Zero); Say("settings read again"); return; }
    if (what < 14) { byte[][] all = { new byte[] { 0x44, 0x5B }, new byte[] { 0x09, 0x12 }, new byte[] { 0x25, 0x5B, 0xA2, 0x12 }, new byte[] { 0x27, 0x5B, 0xA2, 0x12 }, new byte[] { 0x20, 0x5B } }; var k = all[any.Next(all.Length)]; var held = new byte[k.Length - 1]; Array.Copy(k, 1, held, 0, held.Length); Key(k[0], held); Say("keys " + BitConverter.ToString(k)); Thread.Sleep(any.Next(400)); return; }
    if (what < 34) { if (Class(GetForegroundWindow()).StartsWith("Dockt")) { byte k = Plain[any.Next(Plain.Length)]; if (any.Next(6) == 0) Key(k, 0x10); else if (any.Next(10) == 0 && k != 0x1B) Key(k, 0x11); else Key(k); Say("key " + k.ToString("x")); } Thread.Sleep(any.Next(60)); return; }
    var ours = new List<IntPtr>(); EnumWindows((x, l) => { var c = Class(x); if (IsWindowVisible(x) && c.StartsWith("Dockt") && c != "DocktLive" && c != "DocktShade") ours.Add(x); return true; }, IntPtr.Zero); if (ours.Count == 0) { Thread.Sleep(200); return; }
    // The one that lies on top is chosen most often: it is what somebody would use.
    var on = ours[any.Next(3) == 0 ? any.Next(ours.Count) : 0]; R r; GetWindowRect(on, out r); if (r.r - r.l < 4 || r.b - r.t < 4) return;
    int px = Math.Max(0, Math.Min(w - 1, any.Next(r.l, r.r))), py = Math.Max(0, Math.Min(h - 1, any.Next(r.t, r.b))); SetCursorPos(px, py); Thread.Sleep(any.Next(10, 90));
    var root = GetAncestor(WindowFromPoint(((long)py << 32) | (uint)px), 2); var name = Class(root); if (!name.StartsWith("Dockt") && name != "Progman" && name != "WorkerW") { Say("over " + name); return; }
    string at = name + " " + px + "," + py;
    if (what < 44) { Say("rests on " + at); Thread.Sleep(any.Next(700)); }
    else if (what < 54) { int by = 120 * any.Next(-4, 5); mouse_event(0x0800, 0, 0, by, IntPtr.Zero); Say("wheel " + by + " on " + at); }
    else if (what < 62) { mouse_event(8, 0, 0, 0, IntPtr.Zero); mouse_event(16, 0, 0, 0, IntPtr.Zero); Say("right press on " + at); }
    else if (what < 72) { mouse_event(2, 0, 0, 0, IntPtr.Zero); int steps = any.Next(3, 14), dx = any.Next(-60, 60), dy = any.Next(-40, 40); for (int i = 0; i < steps; i++) { SetCursorPos(px + dx * i, py + dy * i); Thread.Sleep(12); } if (any.Next(5) == 0) Key(0x1B); mouse_event(4, 0, 0, 0, IntPtr.Zero); Say("pulls " + at + " by " + dx * steps + "," + dy * steps); }
    else if (what < 75) { mouse_event(2, 0, 0, 0, IntPtr.Zero); mouse_event(4, 0, 0, 0, IntPtr.Zero); mouse_event(2, 0, 0, 0, IntPtr.Zero); mouse_event(4, 0, 0, 0, IntPtr.Zero); Say("two presses on " + at); }
    else { mouse_event(2, 0, 0, 0, IntPtr.Zero); mouse_event(4, 0, 0, 0, IntPtr.Zero); Say("press on " + at); }
    Thread.Sleep(any.Next(120));
  }
}
"@
if (-not ("M" -as [type])) { "FAILED  the hand was not made"; exit 1 }
[void][M]::SetProcessDPIAware(); $fails = 0; $nul = [NullString]::Value; $jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Picture($name) { $a = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object Drawing.Bitmap $a.Width, $a.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose(); $m = New-Object IO.MemoryStream; $b.Save($m, $jpeg, $null); $b.Dispose(); "LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace "(.{40})", '$1.') }
$env:DOCKT_FOLDER = "$PWD\monkey"; $env:KASHKOOL_STYLE = "$PWD\monkey-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_HARMLESS = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
$look = @("Windows", "Clear", "Liquid Glass", "Kashkool", "Mac", "Aero", "Linux", "Frosted")[$Seed % 8]; $language = @("en", "ar")[$Seed % 2]; $first = "look=$look`r`ndark=$($Seed % 2)`r`ndock=1`r`nlanguage=$language`r`ntiling=$([int]($Seed % 3 -eq 0))`r`ntile_used=1`r`n"
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", $first); [IO.File]::WriteAllText("$env:DOCKT_FOLDER\desk.txt", "calendar`t1400`t160`t1`r`nclock`t1400`t560`t1`r`ntodo`t60`t560`t0`r`nnotes`t60`t160`t0`r`nmoon`t400`t160`t1`r`ntimer`t400`t560`t2`r`n")
Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; (New-Object -ComObject Shell.Application).MinimizeAll()
function Start-It { $script:p = Start-Process $Exe -PassThru; $null = $script:p.Handle; Start-Sleep 7 }
function Ended($what) {
  if (-not $script:p.HasExited) { return $false }
  $code = "{0:X8}" -f $script:p.ExitCode; $why = Get-Content "$env:DOCKT_FOLDER\crash.txt" -ErrorAction SilentlyContinue
  if ($why -or $code -match "^[C8]") { "FAILED  $what`: it stopped with $code after $([M]::Count) things: $why" | Out-Host; $script:fails++; [M]::Did | Select-Object -Last 14 | ForEach-Object { "        $_" } | Out-Host; Remove-Item "$env:DOCKT_FOLDER\crash.txt" -ErrorAction SilentlyContinue; Get-WinEvent -FilterHashtable @{ LogName = "Application"; Id = 1000 } -MaxEvents 1 -ErrorAction SilentlyContinue | ForEach-Object { "        $(($_.Message -split "`n")[0..6] -join ' ')" | Out-Host } } else { "        it was quit ($code), $(@(Get-Process Dockt -ErrorAction SilentlyContinue).Count) run now, after: $(([M]::Did | Select-Object -Last 5) -join '; ')" | Out-Host }
  $true
}
"seed $Seed, $look, $language"; [M]::Begin($Seed); Start-It; "at first: $([M]::Uses($p))"; $until = (Get-Date).AddMinutes($Minutes); $tell = (Get-Date).AddMinutes(2); $hung = 0
while ((Get-Date) -lt $until -and $fails -lt 12) {
  foreach ($i in 1..12) { [M]::Once() }
  if (Ended "the hand") { Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1; Start-It; continue }
  if (-not [M]::Answers()) { Start-Sleep 4; if (-not $p.HasExited -and -not [M]::Answers()) { "FAILED  it doesn't answer any more"; $fails++; [M]::Did | Select-Object -Last 14 | ForEach-Object { "        $_" }; Picture "hung-$fails"; Stop-Process $p -Force; Start-Sleep 3; Start-It } }
  if ((Get-Date) -gt $tell) { "after $([M]::Count) things: $([M]::Uses($p))"; $tell = (Get-Date).AddMinutes(2); Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.ProcessName -notmatch "Dockt|powershell|pwsh|cmd|conhost|WindowsTerminal|explorer|Runner|hosted" } | Stop-Process -Force -ErrorAction SilentlyContinue }
}
Picture "monkey-$Seed"; Start-Sleep 20; "at rest: $([M]::Uses($p))"; "did $([M]::Count) things"
Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 4
# Every file spoiled.
Remove-Item "$env:DOCKT_FOLDER\crash.txt" -ErrorAction SilentlyContinue; $keep = "$PWD\monkey-keep"; Remove-Item $keep -Recurse -Force -ErrorAction SilentlyContinue; Copy-Item $env:DOCKT_FOLDER $keep -Recurse; $any = New-Object Random $Seed
$files = @(Get-ChildItem $keep -File | Where-Object { $_.Length -gt 0 -and $_.Length -lt 400KB -and $_.Name -notmatch "^(state|find|edit|dock|desk|frames|began|notes-seen)\.txt$|\.(png|jpg|log)$" } | ForEach-Object Name) + "desk.txt" | Sort-Object -Unique; "files: $($files -join ', ')"
foreach ($round in 1..14) {
  Remove-Item "$env:DOCKT_FOLDER\*" -Recurse -Force -ErrorAction SilentlyContinue; Copy-Item "$keep\*" $env:DOCKT_FOLDER -Recurse -Force
  foreach ($f in $files) {
    $b = [IO.File]::ReadAllBytes("$keep\$f"); $t = [Text.Encoding]::UTF8.GetString($b)
    switch ($round % 7) {
      0 { $b = New-Object byte[] 700; $any.NextBytes($b) }
      1 { $b = $b[0..([int]($b.Length * $any.NextDouble()))] }
      2 { $b = [Text.Encoding]::UTF8.GetBytes([regex]::Replace($t, "-?\d+(\.\d+)?", { param($m) if ($any.Next(3)) { $m.Value } else { @("0", "-1", "99999999999999999999", "NaN", "inf", "-0.0", "65536", "1e30", "")[$any.Next(9)] } })) }
      3 { for ($i = 0; $i -lt 30; $i++) { $b[$any.Next($b.Length)] = $any.Next(256) } }
      4 { $b = [Text.Encoding]::UTF8.GetBytes(($t -replace "[a-z]{3}", ([string][char]0x0130 + [char]0x0627 + [char]0xD83D + [char]0xDE00))) }
      5 { $l = $t -split "`r?`n"; $b = [Text.Encoding]::UTF8.GetBytes((($l | Sort-Object { $any.Next() }) + $l + $l) -join "`n") }
      6 { $b = [Text.Encoding]::UTF8.GetBytes(($t -replace "[=\t]", @("", "==", "`t`t`t")[$any.Next(3)])) }
    }
    [IO.File]::WriteAllBytes("$env:DOCKT_FOLDER\$f", [byte[]]$b)
  }
  [M]::Did.Clear(); Start-It; foreach ($i in 1..60) { if (-not $p.HasExited) { [M]::Once() } }
  if (-not (Ended "spoiled files, round $round")) { if ([M]::Answers()) { "ok      spoiled files, round $round" } else { "FAILED  spoiled files, round ${round}: it doesn't answer"; $fails++; Picture "spoiled-$round" } }
  Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2; Get-Process msedge, notepad, SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
}
Get-Content "$env:DOCKT_FOLDER\stuck.txt" -TotalCount 260 -ErrorAction SilentlyContinue | ForEach-Object { "STUCK $_" }
"$fails failed"; if ($fails) { exit 1 }
