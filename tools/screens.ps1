# Two screens, the second as wide as Bashar's (5120x1440): this machine gets one that is not there, from a free driver.
# Every window has to open on the screen where it was asked for, each screen tiles by itself, and nothing slides across.
param([string]$Exe = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  public static int[] Where(IntPtr h) { R r; GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int s);
  public static int[] Seen(IntPtr h) { R r; DwmGetWindowAttribute(h, 9, out r, 16); return new int[] { r.l, r.t, r.r, r.b }; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string d, byte[] m, IntPtr h, uint f, IntPtr l);
  public static int Size(string d, int w, int h) { var m = new byte[220]; m[68] = 220; BitConverter.GetBytes(0x180000).CopyTo(m, 72); BitConverter.GetBytes(w).CopyTo(m, 172); BitConverter.GetBytes(h).CopyTo(m, 176); return ChangeDisplaySettingsExW(d, m, IntPtr.Zero, 1, IntPtr.Zero); }
}
"@
[L]::SetProcessDPIAware() | Out-Null
# ---- the second screen
New-Item -ItemType Directory -Force C:\VirtualDisplayDriver, "$PWD\vdd" | Out-Null
[IO.File]::WriteAllText("C:\VirtualDisplayDriver\vdd_settings.xml", "<?xml version='1.0' encoding='utf-8'?><vdd_settings><monitors><count>1</count></monitors><gpu><friendlyname>default</friendlyname></gpu><global><g_refresh_rate>60</g_refresh_rate></global><resolutions><resolution><width>5120</width><height>1440</height><refresh_rate>60</refresh_rate></resolution><resolution><width>1920</width><height>1080</height><refresh_rate>60</refresh_rate></resolution></resolutions></vdd_settings>")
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
foreach ($s in [Windows.Forms.Screen]::AllScreens) { "screen $($s.DeviceName) $($s.Bounds) first $($s.Primary)" }
$other = [Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | Select-Object -First 1
if (-not $other) { "FAILED  there is no second screen"; exit 1 }
"to 5120x1440: $([L]::Size($other.DeviceName, 5120, 1440))"; Start-Sleep 4
Add-Type -Name M -Namespace M -MemberDefinition '[DllImport("user32.dll")] public static extern int GetSystemMetrics(int n);'
$all = [L].Assembly; $code = [Windows.Forms.Screen].GetField("s_screens", "NonPublic,Static"); if ($code) { $code.SetValue($null, $null) }
$one = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $two = ([Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | Select-Object -First 1).Bounds; "one $one two $two"
$fails = 0; function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
$jpeg = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
function Picture($name) {
  $l = [Math]::Min($one.Left, $two.Left); $t = [Math]::Min($one.Top, $two.Top); $w = [Math]::Max($one.Right, $two.Right) - $l; $h = [Math]::Max($one.Bottom, $two.Bottom) - $t
  $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($l, $t, 0, 0, $b.Size); $s = New-Object Drawing.Bitmap $b, 2400, ([int](2400 * $h / $w)); $m = New-Object IO.MemoryStream; $s.Save($m, $jpeg, $null)
  "LOOK $name " + [Convert]::ToBase64String($m.ToArray()); $g.Dispose(); $b.Dispose(); $s.Dispose()
}
function Key($k, $up = $false) { [L]::keybd_event($k, 0, $(if ($up) { 2 } else { 0 }), [UIntPtr]::Zero); Start-Sleep -Milliseconds 100 }
function Tap($k) { Key $k; Key $k $true }
function Win($k) { Key 0x5B; Tap $k; Key 0x5B $true }
function At($x, $y) { [L]::SetCursorPos([int]$x, [int]$y) | Out-Null; [L]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero) }
function Click { [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
function On($class, $screen) { $h = [L]::FindWindowW($class, [NullString]::Value); $r = [L]::Where($h); $m = ($r[0] + $r[2]) / 2; ([L]::IsWindowVisible($h)) -and $m -ge $screen.Left -and $m -lt $screen.Right }
$env:DOCKT_FOLDER = "$PWD\own-screens"; $env:KASHKOOL_STYLE = "$PWD\own-style"; $env:DOCKT_QUIET = "1"; $env:DOCKT_DEMO = "1"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER, $env:KASHKOOL_STYLE | Out-Null
$settings = "$env:DOCKT_FOLDER\settings.txt"; [IO.File]::WriteAllText($settings, "look=Liquid Glass`r`ndark=1`r`ndock=1`r`nsecond=1`r`n")
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1; Start-Process $Exe; Start-Sleep 10
$form = 'Add-Type -AssemblyName System.Windows.Forms, System.Drawing; Add-Type -Name D -Namespace D -MemberDefinition ''[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();''; [D.D]::SetProcessDPIAware() | Out-Null; $f = New-Object Windows.Forms.Form; $f.Text = "Window NAME"; $f.StartPosition = "Manual"; $f.Bounds = New-Object Drawing.Rectangle X, Y, 760, 520; $f.BackColor = [Drawing.Color]::COLOR; [void]$f.ShowDialog()'
function Find($n) { [L]::FindWindowW([NullString]::Value, "Window $n") }
function Window($name, $x, $y, $colour) { Start-Process powershell "-NoProfile", "-WindowStyle", "Hidden", "-EncodedCommand", ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes(($form -creplace "NAME", $name -creplace "\bX\b", $x -creplace "\bY\b", $y -creplace "COLOR", $colour)))); foreach ($n in 1..80) { if ((Find $name) -ne [IntPtr]::Zero) { break }; Start-Sleep -Milliseconds 250 } }
$first = "A", "B", "C"; $second = "D", "E", "F", "G"
Window "A" ($one.Left + 80) 120 "Teal"; Window "B" ($one.Left + 200) 260 "Maroon"; Window "C" ($one.Left + 320) 180 "Navy"
Window "D" ($two.Left + 300) ($two.Top + 200) "Olive"; Window "E" ($two.Left + 900) ($two.Top + 300) "Indigo"; Window "F" ($two.Left + 1800) ($two.Top + 250) "SaddleBrown"; Window "G" ($two.Left + 3000) ($two.Top + 350) "SteelBlue"; Start-Sleep 2
Picture "screens"
# ---- by key, with the mouse and the front window on one screen and then on the other
foreach ($turn in @(($two, "D", "the second screen"), ($one, "A", "the first screen"))) {
  $s = $turn[0]; $r = [L]::Where((Find $turn[1])); At (($r[0] + $r[2]) / 2) ($r[1] + 12); Click; Start-Sleep -Milliseconds 700; $where = $turn[2]
  Tap 0x5B; Start-Sleep 2; Check (On "DocktFind" $s) "Start on $where"; Picture "start-$($turn[1])"; Tap 0x1B; Start-Sleep 1; Tap 0x1B; Start-Sleep 1
  Win 0x41; Start-Sleep 2; Check (On "DocktNotch" $s) "the notch by Windows+A on $where"; Picture "notch-$($turn[1])"; Tap 0x1B; Start-Sleep 2
  Win 0x4E; Start-Sleep 3; Check ((On "DocktSheet" $s) -or (On "DocktNotch" $s)) "the notifications on $where"; Tap 0x1B; Start-Sleep 1; Tap 0x1B; Start-Sleep 2
  [L]::PostMessageW([L]::FindWindowW("DocktEdit", [NullString]::Value), 0x803C, [IntPtr]10, [IntPtr]::Zero) | Out-Null; Start-Sleep 2; Check (On "DocktEdit" $s) "the settings on $where"; Picture "settings-$($turn[1])"; Tap 0x1B; Start-Sleep 1
  Key 0x12; Tap 0x09; Start-Sleep 1; Check (On "DocktSwitch" $s) "Alt+Tab on $where"; Tap 0x1B; Key 0x12 $true; Start-Sleep 1
}
# ---- each screen its own layout
function Rects($names) { $o = [ordered]@{}; foreach ($n in $names) { $o[$n] = [L]::Seen((Find $n)) }; $o }
function Text($r) { ($r.Keys | ForEach-Object { "$_ $($r[$_] -join ',')" }) -join "; " }
function Fits($r, $s) { $k = @($r.Keys); foreach ($n in $k) { $a = $r[$n]; if ($a[0] -lt $s.Left -or $a[2] -gt $s.Right -or $a[1] -lt $s.Top -or $a[3] -gt $s.Bottom) { return $false } }; for ($i = 0; $i -lt $k.Count; $i++) { for ($j = $i + 1; $j -lt $k.Count; $j++) { $a = $r[$k[$i]]; $b = $r[$k[$j]]; if ($a[0] -lt $b[2] -and $b[0] -lt $a[2] -and $a[1] -lt $b[3] -and $b[1] -lt $a[3]) { return $false } } }; $true }
function State { $f = "$env:DOCKT_FOLDER\state.txt"; Remove-Item $f -ErrorAction SilentlyContinue; [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x8006, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep -Milliseconds 900; Get-Content $f }
function Set-It($lines) { $names = $lines | ForEach-Object { ($_ -split "=")[0] }; $s = @(Get-Content $settings | Where-Object { ($_ -split "=")[0] -notin $names }) + $lines; [IO.File]::WriteAllLines($settings, $s); [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x800b, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 2 }
Set-It "tiling=1", "layout=0"; $a = Rects $first; $b = Rects $second; Picture "both-tiled"; $all = @(State); $all | Where-Object { $_ -match "^(tile|glide|room) " }; $keys = @($all | Where-Object { $_ -match "^screen " }); $keys
Check ((Fits $a $one) -and (Fits $b $two)) "both screens tile: $(Text $a) | $(Text $b)"
$k2 = ($keys | Where-Object { ($_ -split " ")[2] -eq "$($two.Left)" } | Select-Object -First 1) -split " "; $k1 = ($keys | Where-Object { ($_ -split " ")[2] -eq "$($one.Left)" } | Select-Object -First 1) -split " "
Set-It "tile_screens=$($k1[1]):off;$($k2[1]):5"; $a = Rects $first; $b = Rects $second; Picture "one-off"; Check (-not (Fits $a $one) -and (Fits $b $two)) "the first off, the wide one with a wide middle: $(Text $a) | $(Text $b)"
Set-It "tile_screens=$($k1[1]):2;$($k2[1]):4"; $a = Rects $first; $b = Rects $second; Picture "own-each"; Check ((Fits $a $one) -and (Fits $b $two)) "each its own: $(Text $a) | $(Text $b)"
[L]::PostMessageW([L]::FindWindowW("DocktEdit", [NullString]::Value), 0x803C, [IntPtr]10, [IntPtr]::Zero) | Out-Null; Start-Sleep 2; Picture "settings-screens"; Tap 0x1B; Start-Sleep 1
# ---- aside: each to the edges of its own screen
Win 0x44; Start-Sleep -Milliseconds 200; Picture "aside-half"; Start-Sleep 2; Picture "aside"; Win 0x44; Start-Sleep 3; $c = Rects $first; $d = Rects $second
Check ((Text $c) -eq (Text $a) -and (Text $d) -eq (Text $b)) "Windows+D and back on both: $(Text $c) | $(Text $d)"
# ---- pulled from one screen to the other
$r = $c["A"]; $x = ($r[0] + $r[2]) / 2; $y = $r[1] + 12; $tx = $two.Left + 2000; $ty = $two.Top + 500; At $x $y; Start-Sleep -Milliseconds 300; [L]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); foreach ($n in 1..40) { [L]::SetCursorPos([int]($x + ($tx - $x) * $n / 40), [int]($y + ($ty - $y) * $n / 40)) | Out-Null; Start-Sleep -Milliseconds 20 }; [L]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 2
$a = Rects $first; $b = Rects $second; Picture "carried"; "carried over: $(Text $a) | $(Text $b)"; State | Where-Object { $_ -match "^glide" }
[L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3
"$fails failed"; exit $(if ($fails) { 1 } else { 0 })
