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
  [StructLayout(LayoutKind.Sequential)] struct HEAD { public int size, w, h; public short planes, bits; public int way, len, x, y, used, need; }
  [DllImport("gdi32.dll")] static extern int GetDIBits(IntPtr dc, IntPtr b, uint a, uint n, byte[] to, ref HEAD h, uint u);
  [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr LoadImageW(IntPtr i, string f, uint t, int x, int y, uint how);
  [DllImport("user32.dll")] static extern IntPtr GetCursorFrameInfo(IntPtr c, IntPtr n, uint step, out uint rate, out uint steps);
  public static IntPtr FromFile(string f) { return LoadImageW(IntPtr.Zero, f, 2, 32, 32, 0x10); }
  // How many points are clear, half clear and full, and how many pictures it has.
  public static string Alpha(IntPtr c) { ICON i; if (!GetIconInfo(c, out i)) return "none"; uint rate = 0, steps = 0; try { GetCursorFrameInfo(c, IntPtr.Zero, 0, out rate, out steps); } catch (Exception) { } if (i.colour == IntPtr.Zero) return "two colours, pictures " + steps; MAP m; GetObjectW(i.colour, Marshal.SizeOf(typeof(MAP)), out m); var h = new HEAD(); h.size = 40; h.w = m.w; h.h = -m.h; h.planes = 1; h.bits = 32; var b = new byte[m.w * m.h * 4]; GetDIBits(GetDC(IntPtr.Zero), i.colour, 0, (uint)m.h, b, ref h, 0); int none = 0, half = 0, full = 0; for (int n = 3; n < b.Length; n += 4) if (b[n] == 0) none++; else if (b[n] == 255) full++; else half++; DeleteObject(i.mask); DeleteObject(i.colour); return m.w + " wide, " + m.bits + " bits, clear " + none + " half " + half + " full " + full + ", pictures " + steps + " at " + rate; }
  [StructLayout(LayoutKind.Sequential)] struct KEYS { public int size, flags, top, time, fast, a, b; }
  [DllImport("user32.dll")] static extern bool SystemParametersInfoW(uint a, uint b, ref KEYS k, uint d);
  // The pointer is there without a mouse too, once it can be moved with the keys.
  public static bool There() { var k = new KEYS(); k.size = 28; k.flags = 3; k.top = 100; k.time = 3000; return SystemParametersInfoW(0x37, 28, ref k, 0); }
  public static bool Lively() { return SystemParametersInfoW(0x1043, 0, (IntPtr)1, 2); }
  [DllImport("user32.dll")] static extern int FillRect(IntPtr dc, int[] r, IntPtr b);
  [DllImport("gdi32.dll")] static extern IntPtr CreateSolidBrush(uint c);
  [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc, int x, int y);
  // Drawn on the screen itself, on white: a row of points.
  public static string OnScreen(IntPtr c) { var dc = GetDC(IntPtr.Zero); FillRect(dc, new[] { 600, 300, 680, 380 }, CreateSolidBrush(0xFFFFFF)); DrawIconEx(dc, 610, 310, c, 0, 0, 0, IntPtr.Zero, 3); var o = ""; for (int x = 608; x < 626; x++) o += GetPixel(dc, x, 319).ToString("x6") + " "; return o; }
  public static bool Big(int size) { return SystemParametersInfoW(0x2029, 0, (IntPtr)size, 1); }
  public static string Shown() { var i = new INFO(); i.size = Marshal.SizeOf(typeof(INFO)); GetCursorInfo(ref i); foreach (int id in new[] { 32512, 32649, 32513, 32514, 32650 }) if (Load(id) == i.cursor) return id + " " + i.flags; return "other " + i.flags; }
}
"@
$fails = 0
function Check($ok, $what) { if ($ok) { "ok    $what" } else { "FAIL  $what"; $script:fails++ } }
$ids = 32512, 32649, 32513, 32514, 32650, 32515, 32516, 32642, 32643, 32644, 32645, 32646, 32648, 32651
function Mark($id, $step = 0) {
  $b = New-Object Drawing.Bitmap 128, 128, ([Drawing.Imaging.PixelFormat]::Format24bppRgb); $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::Gray); $dc = $g.GetHdc(); [C]::Draw($dc, 0, 0, $id, $step) | Out-Null; $g.ReleaseHdc($dc); $g.Dispose()
  $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Png); [BitConverter]::ToString([Security.Cryptography.SHA1]::HashData($m.ToArray())).Substring(0, 11)
}
function Marks { ($ids | ForEach-Object { Mark $_ }) -join " " }
function Say($name, $b) { $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg); "LOOK $name $([Convert]::ToBase64String($m.ToArray()))" }
function Registry { (Get-Item "HKCU:\Control Panel\Cursors").GetValueNames() | Sort-Object | ForEach-Object { "$_=" + (Get-Item "HKCU:\Control Panel\Cursors").GetValue($_, "", "DoNotExpandEnvironmentNames") + ":" + (Get-Item "HKCU:\Control Panel\Cursors").GetValueKind($_) } | Out-String }
$env:DOCKT_FOLDER = Join-Path $env:TEMP "dockt-cursors"; Remove-Item $env:DOCKT_FOLDER -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $env:DOCKT_FOLDER | Out-Null
function Start-Dockt($look, $more = "") {
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nnotch=0`r`nlook=$look`r`ndock=1`r`ncursors=1`r`n$more"); $script:p = Start-Process $Exe -PassThru
  foreach ($n in 1..80) { Start-Sleep -Milliseconds 250; if ([C]::FindWindowW("Dockt", [NullString]::Value) -ne [IntPtr]::Zero) { break } }
}
function Stop-Dockt { [C]::PostMessageW([C]::FindWindowW("Dockt", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; $script:p.WaitForExit(10000) | Out-Null }
function Wait-Other($than) { foreach ($n in 1..60) { if ((Marks) -ne $than) { return $n * 250 }; Start-Sleep -Milliseconds 250 }; 0 }
"pointer without a mouse: $([C]::There())"; [C]::SetCursorPos(500, 420) | Out-Null; [C]::mouse_event(1, 3, 0, 0, [IntPtr]::Zero); Start-Sleep 1
"animations on: $([C]::Lively())"
"own bigger: $([C]::Big(64)) $([C]::Size(32512))"; [C]::Anew(); Start-Sleep 1; "read anew $([C]::Size(32512))"; [C]::Big(32) | Out-Null; [C]::Anew(); Start-Sleep 1; "back $([C]::Size(32512))"
"own on the screen: $([C]::OnScreen([C]::Load(32512)))"
foreach ($id in 32512, 32514) { "own ${id}: $([C]::Alpha([C]::Load($id)))" }
$own = Marks; $reg = Registry; "own: $([C]::Size(32512)); shown $([C]::Shown())"; $reg
$looks = "Island", "Windows", "Mac", "Liquid", "Frosted", "Aero", "Midnight", "Pure black", "Pure white", "Wallpaper", "Terminal", "Kashkool", "GNOME", "Plasma", "Tiling"
$sheet = New-Object Drawing.Bitmap 1024, 960, ([Drawing.Imaging.PixelFormat]::Format24bppRgb); $g = [Drawing.Graphics]::FromImage($sheet); $row = 0; $seen = @{}
foreach ($look in $looks) {
  Start-Dockt $look; $took = Wait-Other $own; Start-Sleep -Milliseconds 600; $now = Marks
  Check ($now -ne $own -and -not $seen[$now]) "${look}: its own cursors are there (after $took ms), arrow $([C]::Size(32512)), hand $([C]::Size(32649))"; $seen[$now] = 1
  if ($look -eq "Mac") { foreach ($id in 32512, 32514) { "ours ${id}: $([C]::Alpha([C]::Load($id)))" }; $f = (Get-ChildItem "$env:DOCKT_FOLDER\cursors" -Recurse -Filter Arrow.cur)[0].FullName; "ours on the screen: $([C]::OnScreen([C]::Load(32512)))"; "from the file: $([C]::Alpha([C]::FromFile($f))) and $([C]::Alpha([C]::FromFile($f.Replace('Arrow.cur', 'Wait.ani'))))"
    foreach ($kind in "Format32bppArgb", "Format32bppRgb", "Format24bppRgb") { $t = New-Object Drawing.Bitmap 40, 40, ([Drawing.Imaging.PixelFormat]$kind); $u = [Drawing.Graphics]::FromImage($t); $u.Clear([Drawing.Color]::White); $dc = $u.GetHdc(); [C]::Draw($dc, 0, 0, 32512, 0) | Out-Null; $u.ReleaseHdc($dc); $u.Dispose(); "drawn on ${kind}: $((2..12 | ForEach-Object { $t.GetPixel($_, 9).Name }) -join ' ')" } }
  $same = @(0..13 | Where-Object { ($now -split " ")[$_] -eq ($own -split " ")[$_] }); Check ($same.Count -eq 0) "${look}: every one of them: $($same -join ' ')"
  Check ((Registry) -eq $reg) "${look}: what the person has chosen is untouched"
  $frames = @(0, 8, 16, 24, 32 | ForEach-Object { Mark 32514 $_ } | Select-Object -Unique).Count; Check ($frames -ge 4) "${look}: the wait moves: $frames of 5 pictures differ"
  # Shown on the screen itself, in front of everything, as a person sees them.
  $on = [Drawing.Graphics]::FromHwnd([IntPtr]::Zero)
  for ($n = 0; $n -lt 16; $n++) { $c = @(0xF4F4F4, 0x202024, 0x4A6A8A, 0xB8C4B0)[$n % 4]; $brush = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(0xFF, $c -shr 16, ($c -shr 8) -band 255, $c -band 255)); $on.FillRectangle($brush, $n * 64, 300, 64, 64) }
  $dc = $on.GetHdc(); for ($n = 0; $n -lt 14; $n++) { [C]::Draw($dc, $n * 64 + 16, 316, $ids[$n], 12) | Out-Null }; [C]::Draw($dc, 14 * 64 + 16, 316, 32514, 30) | Out-Null; $on.ReleaseHdc($dc); $on.Dispose()
  $g.CopyFromScreen(0, 300, 0, $row * 64, (New-Object Drawing.Size 960, 64))
  # Pressed on the empty desktop, held, let go.
  $rest = Mark 32512; [C]::SetCursorPos(500, 420 + $row) | Out-Null; foreach ($k in 1..40) { [C]::mouse_event(1, $(if ($k % 2) { 1 } else { -1 }), 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 250; $shown = [C]::Shown(); if ($shown -match '^32512') { break } }
  [C]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 300; $pressed = Mark 32512; $dc = $g.GetHdc(); [C]::Draw($dc, 15 * 64 + 16, $row * 64 + 16, 32512, 0) | Out-Null; $g.ReleaseHdc($dc)
  [C]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 500; $after = Mark 32512
  Check ($pressed -ne $rest -and $after -eq $rest) "${look}: a press shows and leaves again (shown $shown): $rest $pressed $after"
  Stop-Dockt; Start-Sleep -Milliseconds 300; Check ((Marks) -eq $own -and (Registry) -eq $reg) "${look}: closed, the person's own are back"; $row++
}
$g.Dispose(); Say "cursors" $sheet
# Nobody asked for them: a new copy, an update and another style leave the person's own cursor alone.
function Wait-Dockt { foreach ($n in 1..80) { Start-Sleep -Milliseconds 250; if ([C]::FindWindowW("Dockt", [NullString]::Value) -ne [IntPtr]::Zero) { break } }; Start-Sleep 4 }
function Change($text) { [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", $text); [C]::PostMessageW([C]::FindWindowW("Dockt", [NullString]::Value), 0x800b, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 4 }
Remove-Item "$env:DOCKT_FOLDER\*" -Recurse -Force; $script:p = Start-Process $Exe -PassThru; Wait-Dockt; Check ((Marks) -eq $own -and (Registry) -eq $reg) "a new copy leaves the cursor alone"; Stop-Dockt
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "island=1`r`nlook=Mac`r`ndock=1`r`n"); $script:p = Start-Process $Exe -PassThru; Wait-Dockt; Check ((Marks) -eq $own -and (Registry) -eq $reg) "an update from a version before leaves the cursor alone"
foreach ($look in "Liquid", "Kashkool", "Island") { Change "island=1`r`nlook=$look`r`ndock=1`r`n"; Check ((Marks) -eq $own -and (Registry) -eq $reg) "another style ($look) leaves the cursor alone" }
Change "island=1`r`nlook=Mac`r`ndock=1`r`ncursors=1`r`n"; Check ((Marks) -ne $own) "turned on by the person, they come"
Change "island=1`r`nlook=Mac`r`ndock=1`r`ncursors=0`r`n"; Check ((Marks) -eq $own -and (Registry) -eq $reg) "turned off, the person's own are back at once"; Stop-Dockt
# Another size chosen in Windows.
Start-Dockt "Mac"; Wait-Other $own | Out-Null; Start-Sleep 1
Set-ItemProperty "HKCU:\Control Panel\Cursors" CursorBaseSize 64 -Type DWord; "bigger: $([C]::Big(64))"; Start-Sleep 5; $size = [C]::Size(32512); "the size chosen in Windows: $size (this machine does not enlarge its own either)"
$big = New-Object Drawing.Bitmap 400, 100, ([Drawing.Imaging.PixelFormat]::Format24bppRgb); $g = [Drawing.Graphics]::FromImage($big); $g.Clear([Drawing.Color]::White); $dc = $g.GetHdc(); 0..3 | ForEach-Object { [C]::Draw($dc, $_ * 100 + 10, 10, $ids[$_], 12) | Out-Null }; $g.ReleaseHdc($dc); $g.Dispose(); Say "cursors-big" $big
if ($reg -match "CursorBaseSize=(\d+)") { Set-ItemProperty "HKCU:\Control Panel\Cursors" CursorBaseSize ([int]$Matches[1]) -Type DWord } else { Remove-ItemProperty "HKCU:\Control Panel\Cursors" CursorBaseSize }
"as before: $([C]::Big(32))"; Start-Sleep 5; [C]::Anew(); Start-Sleep 5; Check ((Marks) -ne $own) "and ours stay when Windows reads its cursors anew"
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
