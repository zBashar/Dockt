# The mouse cursors of every style: put on, at rest, pressed, waiting, at another size, and the person's own back again.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class C {
  [StructLayout(LayoutKind.Sequential)] struct INFO { public int size, flags; public IntPtr cursor; public int x, y; }
  [StructLayout(LayoutKind.Sequential)] struct ICON { public bool icon; public int x, y; public IntPtr mask, colour; }
  [StructLayout(LayoutKind.Sequential)] struct MAP { public int type, w, h, row; public short planes, bits; public IntPtr at; }
  [DllImport("user32.dll")] static extern bool GetCursorInfo(ref INFO i);
  [DllImport("user32.dll")] static extern bool GetIconInfo(IntPtr c, out ICON i);
  [DllImport("gdi32.dll")] static extern int GetObjectW(IntPtr o, int n, out MAP m);
  [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr o);
  [DllImport("user32.dll")] static extern IntPtr LoadCursorW(IntPtr i, IntPtr n);
  [DllImport("user32.dll")] static extern bool DrawIconEx(IntPtr dc, int x, int y, IntPtr c, int w, int h, uint step, IntPtr b, uint f);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] static extern bool SystemParametersInfoW(uint a, uint b, IntPtr c, uint d);
  public static void Anew() { SystemParametersInfoW(0x57, 0, IntPtr.Zero, 2); }
  public static IntPtr Load(int id) { return LoadCursorW(IntPtr.Zero, (IntPtr)id); }
  public static bool Draw(IntPtr dc, int x, int y, int id, uint step) { return DrawIconEx(dc, x, y, Load(id), 0, 0, step, IntPtr.Zero, 3); }
  public static string Size(int id) { ICON i; if (!GetIconInfo(Load(id), out i)) return "none"; MAP m; GetObjectW(i.mask, Marshal.SizeOf(typeof(MAP)), out m); DeleteObject(i.mask); if (i.colour != IntPtr.Zero) DeleteObject(i.colour); return m.w + " " + i.x + "," + i.y; }
  public static string Shown() { var i = new INFO(); i.size = Marshal.SizeOf(typeof(INFO)); GetCursorInfo(ref i); foreach (int id in new[] { 32512, 32649, 32513, 32514, 32650 }) if (Load(id) == i.cursor) return id + " " + i.flags; return "other " + i.flags; }
}
"@
$fails = 0
function Check($ok, $what) { if ($ok) { "ok    $what" } else { "FAIL  $what"; $script:fails++ } }
$ids = 32512, 32649, 32513, 32514, 32650, 32515, 32516, 32642, 32643, 32644, 32645, 32646, 32648, 32651
function Mark($id, $step = 0) {
  $b = New-Object Drawing.Bitmap 128, 128; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::Gray); $dc = $g.GetHdc(); [C]::Draw($dc, 0, 0, $id, $step) | Out-Null; $g.ReleaseHdc($dc); $g.Dispose()
  $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Png); [BitConverter]::ToString([Security.Cryptography.SHA1]::HashData($m.ToArray())).Substring(0, 11)
}
function Marks { ($ids | ForEach-Object { Mark $_ }) -join " " }
function Say($name, $b) { $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg); "LOOK $name $([Convert]::ToBase64String($m.ToArray()))" }
function Registry { (Get-Item "HKCU:\Control Panel\Cursors").GetValueNames() | Sort-Object | ForEach-Object { "$_=" + (Get-Item "HKCU:\Control Panel\Cursors").GetValue($_, "", "DoNotExpandEnvironmentNames") + ":" + (Get-Item "HKCU:\Control Panel\Cursors").GetValueKind($_) } | Out-String }
$env:DOCKT_FOLDER = Join-Path $env:TEMP "dockt-cursors"; Remove-Item $env:DOCKT_FOLDER -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $env:DOCKT_FOLDER | Out-Null
function Start-Dockt($look, $more = "") {
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nlook=$look`r`ndock=1`r`n$more"); $script:p = Start-Process $Exe -PassThru
  foreach ($n in 1..80) { Start-Sleep -Milliseconds 250; if ([C]::FindWindowW("Dockt", [NullString]::Value) -ne [IntPtr]::Zero) { break } }
}
function Stop-Dockt { [C]::PostMessageW([C]::FindWindowW("Dockt", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; $script:p.WaitForExit(10000) | Out-Null }
function Wait-Other($than) { foreach ($n in 1..60) { if ((Marks) -ne $than) { return $n * 250 }; Start-Sleep -Milliseconds 250 }; 0 }
[C]::SetCursorPos(500, 420) | Out-Null
$own = Marks; $reg = Registry; "own: $([C]::Size(32512)); shown $([C]::Shown())"; $reg
$looks = "Island", "Windows", "Mac", "Liquid", "Frosted", "Aero", "Midnight", "Pure black", "Pure white", "Wallpaper", "Terminal", "Kashkool", "GNOME", "Plasma", "Tiling"
$sheet = New-Object Drawing.Bitmap 1104, 960; $g = [Drawing.Graphics]::FromImage($sheet); $row = 0; $seen = @{}
foreach ($look in $looks) {
  Start-Dockt $look; $took = Wait-Other $own; Start-Sleep -Milliseconds 600; $now = Marks
  Check ($now -ne $own -and -not $seen[$now]) "${look}: its own cursors are there (after $took ms), arrow $([C]::Size(32512)), hand $([C]::Size(32649))"; $seen[$now] = 1
  $same = @(0..13 | Where-Object { ($now -split " ")[$_] -eq ($own -split " ")[$_] }); Check ($same.Count -eq 0) "${look}: every one of them: $($same -join ' ')"
  Check ((Registry) -eq $reg) "${look}: what the person has chosen is untouched"
  $frames = @(0, 8, 16, 24, 32 | ForEach-Object { Mark 32514 $_ } | Select-Object -Unique).Count; Check ($frames -ge 4) "${look}: the wait moves: $frames of 5 pictures differ"
  for ($n = 0; $n -lt 16; $n++) { $c = @(0xF4F4F4, 0x202024, 0x4A6A8A, 0xB8C4B0)[$n % 4]; $brush = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(0xFF, $c -shr 16, ($c -shr 8) -band 255, $c -band 255)); $g.FillRectangle($brush, $n * 64, $row * 64, 64, 64) }
  $dc = $g.GetHdc(); for ($n = 0; $n -lt 14; $n++) { [C]::Draw($dc, $n * 64 + 16, $row * 64 + 16, $ids[$n], 12) | Out-Null }; [C]::Draw($dc, 14 * 64 + 16, $row * 64 + 16, 32514, 26) | Out-Null
  # Pressed on the empty desktop, held, let go.
  $rest = Mark 32512; [C]::SetCursorPos(500, 420 + $row) | Out-Null; Start-Sleep -Milliseconds 200; $shown = [C]::Shown()
  [C]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 300; $pressed = Mark 32512; [C]::Draw($dc, 15 * 64 + 16, $row * 64 + 16, 32512, 0) | Out-Null
  [C]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 500; $after = Mark 32512; $g.ReleaseHdc($dc)
  Check ($pressed -ne $rest -and $after -eq $rest) "${look}: a press shows and leaves again (shown $shown): $rest $pressed $after"
  Stop-Dockt; Start-Sleep -Milliseconds 300; Check ((Marks) -eq $own -and (Registry) -eq $reg) "${look}: closed, the person's own are back"; $row++
}
$g.Dispose(); Say "cursors" $sheet
# Another size chosen in Windows.
Start-Dockt "Mac"; Wait-Other $own | Out-Null; Start-Sleep 1
Set-ItemProperty "HKCU:\Control Panel\Cursors" CursorBaseSize 64 -Type DWord; [C]::Anew(); Start-Sleep 3; $size = [C]::Size(32512); Check ($size -match "^64 ") "the size chosen in Windows counts: $size"
$big = New-Object Drawing.Bitmap 400, 100; $g = [Drawing.Graphics]::FromImage($big); $g.Clear([Drawing.Color]::White); $dc = $g.GetHdc(); 0..3 | ForEach-Object { [C]::Draw($dc, $_ * 100 + 10, 10, $ids[$_], 12) | Out-Null }; $g.ReleaseHdc($dc); $g.Dispose(); Say "cursors-big" $big
if ($reg -match "CursorBaseSize=(\d+)") { Set-ItemProperty "HKCU:\Control Panel\Cursors" CursorBaseSize ([int]$Matches[1]) -Type DWord } else { Remove-ItemProperty "HKCU:\Control Panel\Cursors" CursorBaseSize }
[C]::Anew(); Start-Sleep 3; Check ((Marks) -ne $own) "and ours stay when Windows reads its cursors anew"
# The program ends without a word.
Stop-Process -Id $p.Id -Force; Start-Sleep 5; Check ((Marks) -eq $own -and (Registry) -eq $reg) "after a crash the person's own are back"
# Removal, with a run that crashed and nobody watching.
Start-Dockt "Mac"; Wait-Other $own | Out-Null; Start-Sleep 1; Get-Process Dockt | Stop-Process -Force; Start-Sleep 1; $left = (Marks) -ne $own
Start-Process $Exe "--restore" -Wait; Check ((Marks) -eq $own) "before removal the person's own are back (ours were still there: $left)"
# Switched off.
Start-Dockt "Mac" "cursors=0`r`n"; Start-Sleep 4; Check ((Marks) -eq $own) "switched off, Windows keeps its own"
Stop-Dockt
"$fails failed"
exit $(if ($fails) { 1 } else { 0 })
