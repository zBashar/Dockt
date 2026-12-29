# Takes for the launch videos of the final look: a screen of 2880 x 1620 at 150 %, which this machine gets from a free driver.
# What only the notch and Start do is drawn picture by picture; where windows of other programs move, time runs ten times
# slower for Dockt while the screen is filmed. No pointer in the picture; its places are written down with their time.
param([string]$Exe = ".\Dockt.exe", [string]$Pictures = ".", [string]$Signs = ".", [int]$Slow = 10, [string]$Only = "", [string]$Old = "")
$ErrorActionPreference = "Continue"
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] public static extern uint GetDpiForSystem();
  [DllImport("dwmapi.dll")] public static extern int DwmFlush();
  public static int Black(IntPtr s, int stride, int w, int h) { int n = 0; for (int y = 60; y < h - 140; y += 8) for (int x = 2; x < w; x += 8) if ((Marshal.ReadInt32(s, y * stride + x * 4) & 0xFFFFFF) == 0) n++; return n; }
  [DllImport("msvcrt.dll", CallingConvention = CallingConvention.Cdecl)] public static extern int memcmp(byte[] a, byte[] b, UIntPtr n);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint d);
  [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] public static extern bool Scale(uint a, int b, IntPtr c, uint d);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, byte[] m, IntPtr h, uint f, IntPtr l);
  public static int Size(string d, int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsExW(d, m, IntPtr.Zero, 1, IntPtr.Zero); }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, IntPtr m, IntPtr h, uint f, IntPtr l);
  // The wide screen becomes the first one, the machine's own goes.
  public static string Only(string wide, string old, int w, int h) {
    var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180020).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176);
    var a = ChangeDisplaySettingsExW(wide, m, IntPtr.Zero, 0x10000011, IntPtr.Zero);
    var n = new byte[220]; n[68] = 220; BitConverter.GetBytes(0x180020).CopyTo(n, 72); BitConverter.GetBytes(w).CopyTo(n, 76);
    var b = ChangeDisplaySettingsExW(old, n, IntPtr.Zero, 0x10000001, IntPtr.Zero);
    return a + " " + b + " " + ChangeDisplaySettingsExW(null, IntPtr.Zero, IntPtr.Zero, 0, IntPtr.Zero);
  }
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int s);
  public static int[] Seen(IntPtr h) { R r; DwmGetWindowAttribute(h, 9, out r, 16); return new int[] { r.l, r.t, r.r, r.b }; }
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int t, bool b);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int n);
}
"@
"aware $([L]::SetProcessDpiAwarenessContext([IntPtr](-4)))"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
# ---- the screen
New-Item -ItemType Directory -Force C:\VirtualDisplayDriver, "$PWD\vdd" | Out-Null
[IO.File]::WriteAllText("C:\VirtualDisplayDriver\vdd_settings.xml", "<?xml version='1.0' encoding='utf-8'?><vdd_settings><monitors><count>1</count></monitors><gpu><friendlyname>default</friendlyname></gpu><global><g_refresh_rate>60</g_refresh_rate></global><resolutions><resolution><width>2880</width><height>1620</height><refresh_rate>60</refresh_rate></resolution><resolution><width>1920</width><height>1080</height><refresh_rate>60</refresh_rate></resolution></resolutions></vdd_settings>")
function Fetch($repo, $like) {
  $r = Invoke-RestMethod "https://api.github.com/repos/$repo/releases?per_page=20" -Headers @{ Authorization = "Bearer $env:GH_TOKEN" }
  $a = $r | ForEach-Object { $_.assets } | Where-Object { $_.name -match $like } | Select-Object -First 1; "$repo $($a.name)" | Out-Host
  if (-not $a) { ($r | ForEach-Object { $_.assets.name }) -join " " | Out-Host }
  Invoke-WebRequest $a.browser_download_url -OutFile "$PWD\vdd\$($a.name)"; $d = "$PWD\vdd\$($a.name).d"; Expand-Archive "$PWD\vdd\$($a.name)" $d -Force; $d
}
$driver = Fetch "VirtualDrivers/Virtual-Display-Driver" "^(?!.*(ARM|Control|Companion)).*(Driver|x64|x86).*\.zip$"; $con = Fetch "nefarius/nefcon" "\.zip$"
$inf = Get-ChildItem $driver -Recurse -Filter MttVDD.inf | Sort-Object { $_.FullName -notmatch "x64|x86" } | Select-Object -First 1; $nef = Get-ChildItem $con -Recurse -Filter nefconw.exe | Where-Object { $_.FullName -match "x64" } | Select-Object -First 1
"$($inf.FullName) | $($nef.FullName)"
$cat = Get-ChildItem $inf.DirectoryName -Filter *.cat | Select-Object -First 1
$sign = (Get-AuthenticodeSignature $cat.FullName).SignerCertificate; "signed by $($sign.Subject)"
foreach ($s in "TrustedPublisher", "Root") { $store = New-Object Security.Cryptography.X509Certificates.X509Store $s, "LocalMachine"; $store.Open("ReadWrite"); if ($sign) { $store.Add($sign) }; $store.Close() }
foreach ($a in "--create-device-node --hardware-id Root\MttVDD --class-name Display --class-guid 4d36e968-e325-11ce-bfc1-08002be10318", "--install-driver --inf-path `"$($inf.FullName)`"") { $p = Start-Process $nef.FullName $a -PassThru; $p.WaitForExit(90000) | Out-Null; "nefcon $($p.ExitCode)" }
Start-Sleep 10; & "$env:WINDIR\System32\DisplaySwitch.exe" /extend; Start-Sleep 6
Get-PnpDevice -Class Display -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Status) $($_.FriendlyName)" }
$other = [Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | Select-Object -First 1
if (-not $other) { "FAILED  there is no second screen"; exit 1 }
"size $([L]::Size($other.DeviceName, 2880, 1620))"; Start-Sleep 4
"only it $([L]::Only($other.DeviceName, [Windows.Forms.Screen]::PrimaryScreen.DeviceName, 2880, 1620))"; Start-Sleep 6
"scale $([L]::Scale(0x9F, 2, [IntPtr]::Zero, 1))"; Start-Sleep 5
$W = [L]::GetSystemMetrics(0); $H = [L]::GetSystemMetrics(1); "screen $W x $H, dpi $([L]::GetDpiForSystem())"
if ($W -ne 2880) { "FAILED  the screen is not the wide one"; exit 1 }
$env:DOCKT_FOLDER = "$PWD\own-takes"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; $env:USERNAME = "Bashar"; $env:DOCKT_CLOCK = "21:41"
$out = "$PWD\takes"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE, $out, "$PWD\film" | Out-Null
# The wallpaper as it is: Windows would press it to a JPEG of 85 %.
Set-ItemProperty "HKCU:\Control Panel\Desktop" JPEGImportQuality 100 -Type DWord
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" AppsUseLightTheme 0 -Type DWord
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced" HideIcons 1 -Type DWord; Stop-Process -Name explorer -Force; Start-Sleep 8
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
# Windows writes on the desktop that this is a test machine: a piece of the wallpaper itself lies over it, on the desktop.
$patch = 'Add-Type -AssemblyName System.Windows.Forms, System.Drawing; Add-Type -Name D -Namespace D -MemberDefinition ''[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c); [DllImport("user32.dll")] public static extern int SetWindowLongW(IntPtr h, int i, int v); [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);''; [D.D]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null; $i = New-Object Drawing.Bitmap "FILE"; $c = New-Object Drawing.Bitmap 460, 140; for ($y = 0; $y -lt 140; $y++) { for ($x = 0; $x -lt 460; $x++) { $c.SetPixel($x, $y, $i.GetPixel(2420 + $x, 1350 + $y)) } }; $f = New-Object Windows.Forms.Form; $f.FormBorderStyle = "None"; $f.ShowInTaskbar = $false; $f.StartPosition = "Manual"; $f.Left = 2420; $f.Top = 1350; $f.BackgroundImage = $c; $f.BackgroundImageLayout = "None"; $f.Add_Shown({ [D.D]::SetWindowLongW($f.Handle, -20, 0x08000080) | Out-Null; [D.D]::SetWindowPos($f.Handle, [IntPtr]1, 2420, 1350, 460, 140, 0x30) | Out-Null; $f.Refresh() }); [void]$f.ShowDialog()'
function Wall($name) {
  if ($script:piece) { Stop-Process -Id $script:piece.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 1 }
  [L]::SystemParametersInfoW(0x25, 1, [NullString]::Value, 2) | Out-Null  # a window is dragged whole, not as an outline
  [L]::SystemParametersInfoW(20, 0, (Resolve-Path "$Pictures\$name.jpg").Path, 3) | Out-Null; Start-Sleep 3
  $script:piece = Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-STA", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes(($patch -creplace "FILE", (Resolve-Path "$Pictures\$name.jpg").Path)))) -PassThru; Start-Sleep 5
}
# A window of the machine's own that comes at its start: about its paging file.
function Tidy { Get-Process SystemPropertiesAdvanced, SystemPropertiesPerformance, SystemPropertiesComputerName -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Get-Process | Where-Object { $_.MainWindowTitle -eq "System Properties" } | Stop-Process -Force -ErrorAction SilentlyContinue }
function Bar { [L]::FindWindowW("Dockt", [NullString]::Value) }
function Notch { [L]::FindWindowW("DocktNotch", [NullString]::Value) }
function Start-Window { [L]::FindWindowW("DocktFind", [NullString]::Value) }
function Toggle { [L]::PostMessageW((Start-Window), 0x801E, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 400 }
function Key($k) { [L]::keybd_event($k, 0, 0, [UIntPtr]::Zero); [L]::keybd_event($k, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 150 }
function Tell($what, $with = 0) { [L]::PostMessageW((Bar), 0x8044, [IntPtr]$what, [IntPtr]$with) | Out-Null; Start-Sleep -Milliseconds 80 }
function At($x, $y) { [L]::SetCursorPos($x, $y) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero) }
function State { $f = "$env:DOCKT_FOLDER\notch.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW((Notch), 0x8069, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; foreach ($n in 1..20) { Start-Sleep -Milliseconds 60; if (Test-Path $f) { break } }; Get-Content $f -ErrorAction SilentlyContinue }
function Zone($hit) { $z = (State) -match "zone .* $([regex]::Escape($hit))$" | Select-Object -Last 1; if ($z) { $n = $z -split " "; [int](([int]$n[1] + [int]$n[3]) / 2); [int](([int]$n[2] + [int]$n[4]) / 2) } }
function Start-Dockt($look, $dark) { [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "tile_used=1`r`nlook=$look`r`ndark=$dark`r`ndock=1`r`nmore=date,weather`r`ntown=Riyadh`r`ncursors=0`r`n"); Start-Process $Exe; foreach ($n in 1..30) { Start-Sleep -Milliseconds 400; if ((Notch) -ne [IntPtr]::Zero) { break } }; Start-Sleep 9; Tidy }
function Stop-Dockt { [L]::PostMessageW((Bar), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; foreach ($n in 1..20) { Start-Sleep -Milliseconds 300; if (-not (Get-Process Dockt -ErrorAction SilentlyContinue)) { break } }; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force }
$b = New-Object Drawing.Bitmap $W, $H, ([Drawing.Imaging.PixelFormat]::Format32bppRgb); $g = [Drawing.Graphics]::FromImage($b)
# The screen can be caught half drawn: a picture counts once two in a row are the same, but for what moves in them.
function See($name) {
  $was = $null
  foreach ($try in 1..8) {
    $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $now = foreach ($y in 0..53) { foreach ($x in 0..95) { $b.GetPixel($x * 30 + 7, $y * 30 + 7).ToArgb() } }
    if ($was) { $n = 0; foreach ($i in 0..($now.Count - 1)) { if ($now[$i] -ne $was[$i]) { $n++ } }; if ($n -lt 40) { break }; "$name differs at $n places, once more" }
    $was = $now; Start-Sleep -Milliseconds 400
  }
  $b.Save("$out\$name.png", [Drawing.Imaging.ImageFormat]::Png)
}
$ffmpeg = python -c "import imageio_ffmpeg; print(imageio_ffmpeg.get_ffmpeg_exe())"
function Ff($words) { $p = New-Object Diagnostics.ProcessStartInfo $ffmpeg, "-loglevel error -y $words"; $p.UseShellExecute = $false; $p.RedirectStandardInput = $true; [Diagnostics.Process]::Start($p) }
# The made-up files, and Kept itself as anybody gets it.
$papers = "C:\DUNE"; New-Item -ItemType Directory -Force $papers, "$PWD\pages", "$env:ProgramFiles\Kept" | Out-Null
$give = [ordered]@{ "poster" = "DUNE poster"; "framed" = "Poster framed"; "products" = "Products"; "cups" = "Cups"; "bag" = "Bag No 07"; "box" = "Box" }
foreach ($k in $give.Keys) { Copy-Item "$Pictures\$k.jpg" "$papers\$($give[$k]).jpg"; Copy-Item "$Pictures\$k.jpg" "$PWD\pages\p-$($k[0])$($k.Length).jpg" }
foreach ($n in "bag", "cups", "products") { Copy-Item "$Pictures\$n.jpg" "$env:USERPROFILE\Downloads\$($give[$n]).jpg" }
# What else this machine has under those names is not for the film.
Remove-Item "$Pictures\poster.jpg", "$Pictures\framed.jpg"; Get-ChildItem "$env:ProgramData\Microsoft\Windows\Start Menu\Programs" | Where-Object Name -match "Postgre|Visual|Strawberry|Anaconda|R$" | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
curl.exe -sSL -o "$env:ProgramFiles\Kept\Kept.exe" https://github.com/zBashar/Kept/releases/latest/download/Kept.exe; "Kept $((Get-Item "$env:ProgramFiles\Kept\Kept.exe").Length)"
$shell = New-Object -ComObject WScript.Shell
foreach ($n in "Snipt", "Typt") {
  $d = "$env:ProgramFiles\$n"; New-Item -ItemType Directory -Force $d | Out-Null; $ico = (Resolve-Path "$Signs\$n.ico").Path
  powershell -NoProfile -Command "`$c = New-Object Microsoft.CSharp.CSharpCodeProvider; `$p = New-Object System.CodeDom.Compiler.CompilerParameters; `$p.GenerateExecutable = `$true; `$p.OutputAssembly = '$d\$n.exe'; `$p.CompilerOptions = '/target:winexe /win32icon:$ico'; `$r = `$c.CompileAssemblyFromSource(`$p, 'public class P { public static void Main() {} }'); `$r.Errors"
  $l = $shell.CreateShortcut("$env:ProgramData\Microsoft\Windows\Start Menu\Programs\$n.lnk"); $l.TargetPath = "$d\$n.exe"; $l.Save(); "$n $(Test-Path "$d\$n.exe")"
}
$l = $shell.CreateShortcut("$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Kept.lnk"); $l.TargetPath = "$env:ProgramFiles\Kept\Kept.exe"; $l.Save()
Start-Sleep 4
$known = Get-StartApps; $pins = foreach ($n in "Kept", "Snipt", "Typt", "Settings", "Terminal", "File Explorer", "Calculator", "Notepad", "Photos", "Paint", "Clock", "Microsoft Edge", "Snipping Tool", "Character Map", "Control Panel", "Task Manager", "WordPad", "Magnifier", "Remote Desktop Connection", "Windows Media Player Legacy", "Steps Recorder") { $known | Where-Object Name -eq $n | Select-Object -First 1 | ForEach-Object { "shell:AppsFolder\$($_.AppID)" } }
[IO.File]::WriteAllText("$env:DOCKT_FOLDER\brought.txt", "0"); [IO.File]::WriteAllLines("$env:DOCKT_FOLDER\menu.txt", [string[]]$pins); "on the menu: $($pins.Count) $($pins -join ' | ')"
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
[IO.File]::WriteAllLines("$env:DOCKT_FOLDER\pins.txt", [string[]]@("Kept", "Snipt", "Typt" | ForEach-Object { $f = "$env:ProgramFiles\$_\$_.exe"; "$($f.ToLower())`t$_`t$f" }) + "$($edge.ToLower())`tMicrosoft Edge`t$edge")

# ---- picture by picture: the notch and Start
$none = [IntPtr]::Zero; $area = New-Object Drawing.Rectangle 0, 0, $W, $H; $bytes = New-Object byte[] ($W * $H * 4); $twin = New-Object byte[] ($W * $H * 4)
# Time stands still for Dockt between two steps: once two pictures in a row are the same, none of them was caught half drawn.
function Grab($into) { $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $d = $b.LockBits($area, 1, $b.PixelFormat); [Runtime.InteropServices.Marshal]::Copy($d.Scan0, $into, 0, $into.Length); $b.UnlockBits($d) }
function Take($name, $wall, $frames, $song, $plan) {
  if ($Only -and $name -notmatch $Only) { return }
  Wall $wall; $env:DOCKT_FILM = "1"; At 60 1100; Start-Dockt "Liquid Glass" 1; $n = Notch; $start = Start-Window; Tell $song
  $film = Ff "-f rawvideo -pix_fmt bgr0 -s ${W}x$H -framerate 60 -i - -c:v libx264 -preset fast -crf 7 -pix_fmt yuv420p `"$out\$name.mp4`""
  foreach ($f in -150..$frames) {
    if ($f -ge 0 -and $plan[$f]) { & $plan[$f] | Out-Null }
    [L]::SendMessageTimeoutW($n, 0x806A, [IntPtr](16 + [int]([Math]::Abs($f) % 3 -gt 0)), $none, 0, 4000, [ref]$none) | Out-Null; $none = [IntPtr]::Zero
    [L]::SendMessageTimeoutW($start, 0x8024, [IntPtr]::Zero, $none, 0, 4000, [ref]$none) | Out-Null; $none = [IntPtr]::Zero
    if ($f -ge 0) {
      [L]::DwmFlush() | Out-Null; Grab $bytes
      foreach ($try in 1..6) { Grab $twin; if ([L]::memcmp($bytes, $twin, [UIntPtr]$bytes.Length) -eq 0) { break }; $script:torn++; $bytes, $twin = $twin, $bytes }
      $film.StandardInput.BaseStream.Write($bytes, 0, $bytes.Length)
      if ($f -eq [int]($frames / 2)) { See "half $name" }
    }
  }
  "$name was caught half drawn $($script:torn) times and taken again"; $script:torn = 0
  $film.StandardInput.Close(); $film.WaitForExit(120000) | Out-Null; "$name $((Get-Item "$out\$name.mp4").Length)"; Stop-Dockt; Remove-Item Env:DOCKT_FILM
}
$script:to = @{}
function Press { [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
function Off { At 60 1100 }
Take "1 music and volume" violet 440 0 @{ 60 = { Tell 1 }; 180 = { Tell 13 80 }; 210 = { Tell 13 72 }; 217 = { Tell 13 64 }; 224 = { Tell 13 56 } }
Take "2 board" violet 560 1 @{ 60 = { At 1442 20 }; 118 = { foreach ($h in "Part(0)", "Moon", "Song", "Day(12)") { $script:to[$h] = Zone $h }; $script:all = (State) -match "zone" }
  130 = { $a = $to["Part(0)"]; At $a[0] $a[1] }; 160 = { $a = $to["Moon"]; At $a[0] $a[1] }; 190 = { if ($to["Song"]) { $a = $to["Song"] } else { $a = 560, 90 }; At $a[0] $a[1] }; 220 = { $a = $to["Day(12)"]; At $a[0] $a[1] }; 262 = { Off } }
"pointer: $(($to.Keys | ForEach-Object { "$_ $($to[$_] -join ',')" }) -join '; ')"; $all
$keys = @{ 60 = { Toggle }; 300 = { Toggle } }; $n = 130; foreach ($c in "POSTER".ToCharArray()) { $keys[$n] = [scriptblock]::Create("Key $([int]$c)"); $n += 9 }
Take "3 start" indigo 480 0 $keys
Take "5 notification and timer" green 620 0 @{ 60 = { Tell 12 }; 420 = { Tell 14 5 } }
Take "8 moon" crimson 460 1 @{ 60 = { At 1442 20 }; 118 = { $script:to["Moon"] = Zone "Moon" }; 130 = { $a = $to["Moon"]; At $a[0] $a[1] }; 150 = { Press }; 300 = { Off } }

# ---- the eight styles, all from the same place
Wall "magenta"
foreach ($l in "Windows", "Mac", "Liquid Glass", "Aero", "Clear", "Linux", "Kashkool", "Frosted") {
  if ($Only -and "7 $l" -notmatch $Only) { continue }
  Off; Start-Dockt $l 1; Tell 1; Start-Sleep 2; At 1442 20; Start-Sleep 3; See "7 $($l -replace ' ', '-')"; Off; Start-Sleep 2; Stop-Dockt
}

# ---- with windows: filmed while time runs slower for Dockt
$env:DOCKT_SLOW = "$Slow"; $settings = "$env:DOCKT_FOLDER\settings.txt"
$head = '<!doctype html><meta charset=utf-8><style>*{box-sizing:border-box}body{margin:0;font:16px Segoe UI;color:#1e2a33;background:#f6efe4;height:100vh;overflow:hidden}h1{font:600 34px Georgia;margin:0 0 18px}li{margin:14px 0}.p{padding:36px 40px}img{display:block}</style>'
$pages = [ordered]@{
  "DUNE Coffee Roasters" = "$head<title>DUNE Coffee Roasters</title><img src=p-p8.jpg style='width:100%;height:58vh;object-fit:cover'><div class=p><h1>Slow roasted, small batches</h1><p>Fresh every Thursday. Riyadh, Jeddah and AlUla.</p></div>"
  "DUNE poster" = "$head<title>DUNE poster</title><body style='background:#182631'><img src=p-p6.jpg style='width:100%;height:100vh;object-fit:contain'>"
  "Launch notes" = "$head<title>Launch notes</title><body style='background:#fffdf7'><div class=p><h1>Launch notes</h1><ul><li>Bags arrive on Tuesday<li>Print the poster, 50 x 70<li>Pictures of No. 07 in the morning light<li>Doors open Thursday at eight</ul></div>"
}
function Find($name) { if ($name -eq "Kept") { (Get-Process Kept -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1).MainWindowHandle } else { [L]::FindWindowW([NullString]::Value, $name) } }
function Page($name) {
  $f = "$PWD\pages\$($name -replace ' ', '').html"; [IO.File]::WriteAllText($f, $pages[$name])
  Start-Process $edge "--app=file:///$($f -replace '\\', '/')", "--user-data-dir=$PWD\edge", "--no-first-run", "--no-default-browser-check"
  foreach ($n in 1..80) { if ((Find $name) -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 }
}
function Go($x, $y) { [L]::SetCursorPos([int]$x, [int]$y) | Out-Null }
function Down { [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero) }
function Up { [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
function Hand([double]$x, [double]$y, [double]$tx, [double]$ty, $ms) { "POINT $([Math]::Round($clock.Elapsed.TotalSeconds / $Slow, 2)) s ($([int]$x), $([int]$y)) to ($([int]$tx), $([int]$ty)) in $ms ms"; $w = [Diagnostics.Stopwatch]::StartNew(); $all = $ms * $Slow; while ($w.ElapsedMilliseconds -lt $all) { $p = $w.ElapsedMilliseconds / $all; $p = $p * $p * (3 - 2 * $p); Go ($x + ($tx - $x) * $p) ($y + ($ty - $y) * $p); Start-Sleep -Milliseconds 8 }; Go $tx $ty }
function Rest($ms) { Start-Sleep -Milliseconds ($ms * $Slow) }
function Mark($name) { "MARK $([Math]::Round($clock.Elapsed.TotalSeconds / $Slow, 2)) s $name" }
function Tiling($on, $layout) {
  $s = @(Get-Content $settings | Where-Object { $_ -notmatch "^(tiling|layout)=" }) + "tiling=$on", "layout=$layout"; [IO.File]::WriteAllLines($settings, $s)
  [L]::PostMessageW((Bar), 0x800b, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
}
# Spread out, as somebody leaves them.
function Spread { foreach ($w in @("Launch notes", 1780, 200, 860, 640), @("DUNE poster", 1500, 640, 900, 780), @("DUNE Coffee Roasters", 180, 560, 1160, 840), @("Kept", 520, 160, 1300, 900)) { $h = Find $w[0]; "$($w[0]) $h"; if ($h) { [L]::MoveWindow($h, $w[1], $w[2], $w[3], $w[4], $true) | Out-Null; [L]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 300 } } }
function Film($name, $wall, $do) {
  if ($Only -and $name -notmatch $Only) { return }
  Wall $wall; Off; Spread; Start-Dockt "Liquid Glass" 1; Tell 1; Rest 800; Spread; Start-Sleep 2; Off; Rest 300
  $film = Ff "-f gdigrab -framerate $(60 / $Slow) -draw_mouse 0 -video_size ${W}x$H -i desktop -c:v libx264 -preset ultrafast -crf 4 -pix_fmt yuv444p `"$PWD\take.mkv`""
  $script:clock = [Diagnostics.Stopwatch]::StartNew(); "FILMED $name"; Rest 1000; & $do; Rest 2500
  $film.StandardInput.Write("q"); $film.WaitForExit(60000) | Out-Null
  & $ffmpeg -loglevel error -y -i "$PWD\take.mkv" -vf "setpts=N/60/TB" -r 60 -c:v libx264 -preset fast -crf 8 -pix_fmt yuv420p "$out\$name.mp4"; "$name $((Get-Item "$out\$name.mp4").Length)"; See "last $name"; Stop-Dockt
}
Start-Process "$env:ProgramFiles\Kept\Kept.exe" "`"$papers`""; Start-Sleep 6; foreach ($n in $pages.Keys) { Page $n }; Start-Sleep 5; Tidy; Spread; [L]::SetForegroundWindow((Find "Kept")) | Out-Null; Start-Sleep 1; Key 0x1B; Start-Sleep 1 See "windows"
Film "4 tiling" teal {
  Mark "tiling on, Main left"; Tiling 1 0; Rest 2000
  $a = [L]::Seen((Find "Kept")); $t = [L]::Seen((Find "Launch notes")); $x = ($a[0] + $a[2]) / 2; $y = $a[1] + 16; Go $x $y; Start-Sleep -Milliseconds 500
  Mark "drag"; Down; Start-Sleep -Milliseconds 300; Hand $x $y (($t[0] + $t[2]) / 2) ($t[1] + 120) 900; Rest 500; Mark "let go"; Up; Rest 1700; Off
  Mark "Main centre"; Tiling 1 1; Rest 1700; Mark "Rows"; Tiling 1 2; Rest 900
}
Tiling 0 0
Film "6 dock" amber {
  $items = @(); [L]::PostMessageW([L]::FindWindowW("DocktDock", [NullString]::Value), 0x8047, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 1; $items = @(Get-Content "$env:DOCKT_FOLDER\dock.txt" | Where-Object { $_ -match "^item " } | ForEach-Object { , ($_ -split " ") }); $items | ForEach-Object { $_ -join " " }
  $first = $items[0]; $last = $items[-1]; $k = $items | Where-Object { ($_ -join " ") -match "Kept" } | Select-Object -First 1
  Hand $first[1] 1500 $first[1] $first[2] 250; Hand $first[1] $first[2] $last[1] $last[2] 1400; Hand $last[1] $last[2] $first[1] $first[2] 1100
  if ($k) { Hand $first[1] $first[2] $k[1] $k[2] 300; [L]::SetForegroundWindow((Find "Kept")) | Out-Null; Rest 300; Mark "Kept goes down"; Down; Up; Rest 1400; Mark "Kept comes back"; Down; Up; Rest 1200; Hand $k[1] $k[2] $k[1] 1300 300 }; Off
}
# The black browser was seen in this very scene: six times aside and back with the version of the update page and with this one.
function Black { $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $d = $b.LockBits($area, 1, $b.PixelFormat); $n = [L]::Black($d.Scan0, $d.Stride, $W, $H); $b.UnlockBits($d); $n }
function WinD { [L]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); Key 0x44; [L]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero) }
function Most($ms) { $watch = [Diagnostics.Stopwatch]::StartNew(); $most = 0; while ($watch.ElapsedMilliseconds -lt $ms) { $most = [Math]::Max($most, (Black)) }; $most }
if ($Only -match "8 Win") {
  Wall crimson; $new = $Exe
  foreach ($turn in @(@($Old, "before", 10), @($new, "now", 10), @($Old, "before, real speed", 1), @($new, "now, real speed", 1)) | Where-Object { $_[0] }) {
    $Exe = $turn[0]; $env:DOCKT_SLOW = "$($turn[2])"; Off; Spread; Start-Dockt "Liquid Glass" 1; Start-Sleep 5; Spread; Start-Sleep 3; $line = "$($turn[1]): at first $(Black)"
    foreach ($round in 1..6) { WinD; $a = Most (700 * $turn[2]); Start-Sleep 2; $c = Black; WinD; $d = Most (700 * $turn[2]); Start-Sleep 2; $line += " | aside $a, resting $c, back $d" }
    "BLACK $line"; Stop-Dockt
  }
  $Exe = $new; $env:DOCKT_SLOW = "$Slow"
}
Film "8 Win+D" crimson {
  Mark "aside"; [L]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); Key 0x44; [L]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero); Rest 1800
  Mark "back"; [L]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); Key 0x44; [L]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero); Rest 700
}
# Everything into the log as well: from there it can be read wherever the store of the pictures cannot.
foreach ($f in Get-ChildItem $out) { "TAKE $($f.Name -replace ' ', '_') " + ([Convert]::ToBase64String([IO.File]::ReadAllBytes($f.FullName)) -replace "(..)", '$1.') }  # dots, for the log puts stars over what looks like one of its secrets
exit 0
