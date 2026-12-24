# Installs the bar on a real Windows desktop the way a person would: over a loose copy that was already in use, into
# Program Files. Then updates it the way the hourly task does, from a server on this machine, installs over it, and
# removes it. Checks that settings stay, that one copy is left and not two, and above all that Windows' own taskbar
# is back after removal. Needs an administrator, as installing does.
# Pictures of the screen go into the log as text: SHOT <name> <base64 png>.
param([string]$Setup = ".\Dockt-Setup.exe", [string]$Loose = ".\Dockt.exe")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
}
"@
[W]::SetProcessDPIAware() | Out-Null
$fails = 0
function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
function Shot($name) {
  $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $b = New-Object Drawing.Bitmap $s.Width, $s.Height
  $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size)
  $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Png)
  "SHOT $name " + [Convert]::ToBase64String($m.ToArray())
}
function Tray { [W]::FindWindowW("Shell_TrayWnd", [NullString]::Value) }
function TrayShows { [W]::IsWindowVisible((Tray)) }
function Bar { [W]::FindWindowW("Dockt", [NullString]::Value) }
function Asking { [W]::FindWindowW("KitSetup", [NullString]::Value) }
function Wait($test, $seconds = 8) { foreach ($n in 1..($seconds * 4)) { if (& $test) { return $true }; Start-Sleep -Milliseconds 250 }; return $false }
function Enter { [W]::PostMessageW((Asking), 0x100, 0x0D, 0) | Out-Null }
# Not "Start-Process -Wait": that also waits for the bar the installer opens.
function Run($file, $with) { $p = Start-Process $file $with -PassThru; $p.Handle | Out-Null; if (-not $p.WaitForExit(60000)) { $p.Kill(); return -1 }; $p.ExitCode }
function Value($key, $name) { (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\$key" -ErrorAction SilentlyContinue).$name }

$Setup = (Resolve-Path $Setup).Path
$home_ = "$env:ProgramFiles\Dockt"
$own = "$env:LOCALAPPDATA\Dockt"
$link = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Dockt.lnk"
$remover = "$home_\Uninstall.exe"
$listed = "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Dockt"
function Listed($name) { (Get-ItemProperty $listed -ErrorAction SilentlyContinue).$name }
function Started { (Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -ErrorAction SilentlyContinue).Dockt }
function Task { schtasks /query /tn "Dockt update" 2>$null | Out-Null; $LASTEXITCODE -eq 0 }
function Running { @(Get-Process Dockt -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq "$home_\Dockt.exe" }).Count }
"Windows " + [Environment]::OSVersion.Version
Check (TrayShows) "the taskbar of Windows shows to begin with"
Check (-not (Test-Path $home_)) "the bar is not installed on this PC yet"

# ---- someone who has used the loose file until now, from their Downloads, starting with Windows
$old = "$env:USERPROFILE\Downloads"; New-Item -ItemType Directory -Force $old, $own | Out-Null
Copy-Item $Loose "$old\Dockt.exe"; "x" | Set-Content "$old\Dockt.exe.old123"; "keep" | Set-Content "$old\holiday.txt"
"marked" | Set-Content "$own\mine.txt"
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" Dockt "`"$old\Dockt.exe`""
Start-Process "$old\Dockt.exe"
Check (Wait { (Bar) -ne 0 } 15) "the loose copy runs"
Check (Wait { -not (TrayShows) } 15) "and has put the taskbar of Windows away"

# ---- the window, as a person meets it
Start-Process $Setup
Check (Wait { (Asking) -ne 0 }) "the installer opens"
Start-Sleep 1; Shot "setup asks"
# The mouse on the button and off it again, with pictures on the way: the button must change little by little.
$at = New-Object W+RECT; [W]::GetWindowRect((Asking), [ref]$at) | Out-Null
[W]::SetCursorPos($at.r - 100, $at.b - 50) | Out-Null; Start-Sleep -Milliseconds 60; Shot "setup mouse arriving"; Start-Sleep -Milliseconds 600; Shot "setup mouse on the button"
[W]::SetCursorPos(5, 5) | Out-Null; Start-Sleep -Milliseconds 600
Enter
Check (Wait { (Test-Path "$home_\Dockt.exe") -and (Test-Path $remover) -and (Task) } 30) "Dockt.exe and Uninstall.exe are in Program Files"
Check (Wait { -not (Test-Path "$old\Dockt.exe") } 15) "the loose copy is gone: one bar on the PC, not two"
Check (-not (Test-Path "$old\Dockt.exe.old123")) "and what its updates left beside it"
Check (Test-Path "$old\holiday.txt") "nothing else in that folder is touched"
Check (Test-Path "$own\mine.txt") "the settings are as they were"
Start-Sleep 2; Shot "setup done"
# Windows may start the bar by itself here: on these machines the person has only just signed in, and the bar is
# on the list of what starts then. So the button is pressed only if the window still waits for it.
Enter
Check (Wait { (Running) -ge 1 } 15) "the bar runs from Program Files"
Check (Wait { (Asking) -eq 0 }) "and the installer closes"
Check (Wait { -not (TrayShows) } 15) "the taskbar of Windows is put away"
Check ((Get-Item $remover).Length -lt 1MB) "the uninstaller is small: $((Get-Item $remover).Length) bytes"
Check ((Listed "DisplayName") -eq "Dockt") "Settings > Apps lists it"
Check ((Listed "DisplayVersion") -match "^\d+\.\d+\.\d+") "with its version: $(Listed 'DisplayVersion')"
Check ((Listed "UninstallString") -eq "`"$remover`"") "and with the way to remove it"
Check ((Started) -eq "`"$home_\Dockt.exe`"") "it starts with Windows, from Program Files now"
Check (Test-Path $link) "the Start menu has it"
Check ((New-Object -ComObject WScript.Shell).CreateShortcut($link).TargetPath -eq "$home_\Dockt.exe") "and that opens the installed bar"
Check (Task) "a task of Windows keeps it up to date"
$acl = (Get-Acl $home_).Access | Where-Object { $_.IdentityReference -match "Users|Everyone|Authenticated" -and $_.FileSystemRights -match "Write|Modify|FullControl" }
Check ($null -eq $acl) "ordinary programs cannot change its folder"
Start-Sleep 2; Shot "installed"

# ---- updates, the way the task does them, from a server on this machine
New-Item -ItemType Directory -Force served | Out-Null
Copy-Item $Setup served\Dockt-Setup.exe
$hash = (Get-FileHash served\Dockt-Setup.exe -Algorithm SHA256).Hash.ToLower()
$server = Start-Process python "-m http.server 8123 --bind 127.0.0.1 --directory served" -PassThru -WindowStyle Hidden
Start-Sleep 3
function Offer($version, $sha) { [IO.File]::WriteAllText("$PWD\served\dockt-setup.json", "{`"version`":`"$version`",`"sha256`":`"$sha`"}") }
$env:SETUP_RELEASES = "http://127.0.0.1:8123"
$bar = (Get-Process Dockt | Where-Object { $_.Path -eq "$home_\Dockt.exe" } | Sort-Object StartTime | Select-Object -First 1).Id
$was = (Get-Item "$home_\Dockt.exe").LastWriteTimeUtc
Offer "0.0.1" $hash; $r = Run $remover "/update"; Check ($r -eq 0) "an older version on offer changes nothing ($r)"
Offer "99.0.0" ("0" * 64); $r = Run $remover "/update"; Check ($r -eq 3 -and (Get-Item "$home_\Dockt.exe").LastWriteTimeUtc -eq $was) "a damaged or foreign file is refused ($r)"
Start-Sleep 2
Offer "99.0.0" $hash; $r = Run $remover "/update"; Check ($r -eq 10) "a newer version is installed without a question ($r)"
Check ((Get-Item "$home_\Dockt.exe").LastWriteTimeUtc -gt $was) "the program file is the new one"
Check ($null -ne (Get-Process -Id $bar -ErrorAction SilentlyContinue)) "the running bar was not disturbed"
Check (@(Get-ChildItem $home_ -Filter "Dockt.exe.old*").Count -eq 1) "its file stepped aside: $((Get-ChildItem $home_).Name -join ', ')"
Check (-not (TrayShows)) "the taskbar of Windows stays away through an update"
$server.Kill()
$r = Run $remover "/update"; Check ($r -eq 2) "no server, no harm ($r)"
$env:SETUP_RELEASES = $null
schtasks /run /tn "Dockt update" | Out-Null
$ran = Wait { ((schtasks /query /tn "Dockt update" /fo list /v) -join "`n") -match "Last Result:\s+(0|2|10)\s" } 60
Check $ran "the task itself runs, as Windows, and asks GitHub: $(((schtasks /query /tn 'Dockt update' /fo list /v) | Select-String 'Last Result|Run As User') -join ' / ')"

# ---- installed again over a running bar, by hand
Remove-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" Dockt
$again = Run $Setup "/quiet"
Check ($again -eq 0) "installing again over the running bar works, without a window"
Check (Wait { (Running) -ge 1 } 15) "the bar is back afterwards"
Check (Wait { -not (TrayShows) } 15) "with the taskbar of Windows away"
Check (Test-Path "$own\mine.txt") "the settings folder is as it was"
Check ($null -eq (Started)) "someone who turned off starting with Windows keeps it off"
Check (@(Get-ChildItem $home_).Count -eq 2) "no old files are left lying: $((Get-ChildItem $home_).Name -join ', ')"

# ---- removing, with the bar running
Start-Process $remover
Check (Wait { (Asking) -ne 0 }) "the uninstaller opens"
Start-Sleep 1; Shot "remove asks"
Enter
Check (Wait { (Bar) -eq 0 } 15) "removing closes the bar"
Check (Wait { TrayShows } 15) "THE TASKBAR OF WINDOWS IS BACK"
Check (Wait { -not (Test-Path "$own\taskbar.txt") }) "and nothing is left to bring back"
Check (Wait { -not (Test-Path "$home_\Dockt.exe") } 20) "the program is deleted"
Start-Sleep 1; Shot "removed"
Enter   # the Close button
Check (Wait { (Asking) -eq 0 }) "the uninstaller closes"
Check (Wait { -not (Test-Path $home_) } 20) "the folder of the program is gone"
Check ($null -eq (Listed "DisplayName")) "Settings > Apps no longer lists it"
Check (-not (Test-Path $link)) "the Start menu no longer has it"
Check (-not (Task)) "the task is gone"
Check (@(Get-Process Dockt -ErrorAction SilentlyContinue).Count -eq 0) "nothing of it runs"
Check (Test-Path "$own\mine.txt") "the settings stay, because nobody asked to remove them"
Check (TrayShows) "the taskbar still shows"

# ---- without a window from start to end, settings too
$quiet = Run $Setup "/quiet /nostart"
Check ($quiet -eq 0 -and (Test-Path "$home_\Dockt.exe")) "installing without a window"
Check ((Bar) -eq 0) "/nostart leaves the bar closed"
Check ((Started) -eq "`"$home_\Dockt.exe`"") "a first install starts with Windows"
Copy-Item $remover "$env:TEMP\Uninstall.exe"
$stray = Run "$env:TEMP\Uninstall.exe" "/quiet"
Check ($stray -ne 0 -and (Test-Path "$home_\Dockt.exe")) "a stray copy of the uninstaller removes nothing"
Start-Process "$home_\Dockt.exe"; Wait { (Bar) -ne 0 } 15 | Out-Null; Wait { -not (TrayShows) } 15 | Out-Null
Get-Process Dockt | Sort-Object StartTime | Select-Object -First 1 | Stop-Process -Force   # the bar is killed: its guard should bring the taskbar back
$gone = Run $remover "/quiet /all"
Check ($gone -eq 0) "removing without a window"
Check (Wait { -not (Test-Path $home_) } 20) "the folder of the program is gone again"
Check (-not (Test-Path $own)) "and with /all the settings too"
Check (Wait { TrayShows } 15) "THE TASKBAR OF WINDOWS IS BACK after a killed bar and a removal"

# ---- the window in Arabic, only to look at
$env:SETUP_LANGUAGE = "ar"
Start-Process $Setup; Wait { (Asking) -ne 0 } | Out-Null; Start-Sleep 1; Shot "setup arabic"
[W]::PostMessageW((Asking), 0x10, 0, 0) | Out-Null
Check (Wait { (Asking) -eq 0 }) "the window closes when asked"
Check (-not (Test-Path $home_)) "and closing it installs nothing"

if ($fails) { "$fails FAILED"; exit 1 } else { "all good" }
