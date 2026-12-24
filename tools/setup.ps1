# Installs the bar on a real Windows desktop the way a person would, installs over it, and removes it. Checks that
# nothing asks for an administrator, that settings stay, and above all that Windows' own taskbar is back after removal.
# Pictures of the screen go into the log as text: SHOT <name> <base64 png>.
param([string]$Setup = ".\Dockt-Setup.exe")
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
$home_ = "$env:LOCALAPPDATA\Programs\Dockt"
$own = "$env:LOCALAPPDATA\Dockt"
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Dockt.lnk"
$remover = "$home_\Uninstall.exe"
"Windows " + [Environment]::OSVersion.Version
Check (TrayShows) "the taskbar of Windows shows to begin with"
Check (-not (Test-Path $home_)) "the bar is not on this PC yet"

# ---- the window, as a person meets it
Start-Process $Setup
Check (Wait { (Asking) -ne 0 }) "the installer opens without asking for an administrator"
Start-Sleep 1; Shot "setup asks"
# The mouse on the button and off it again, with pictures on the way: the button must change little by little.
$at = New-Object W+RECT; [W]::GetWindowRect((Asking), [ref]$at) | Out-Null
[W]::SetCursorPos($at.r - 100, $at.b - 50) | Out-Null; Start-Sleep -Milliseconds 60; Shot "setup mouse arriving"; Start-Sleep -Milliseconds 600; Shot "setup mouse on the button"
[W]::SetCursorPos(5, 5) | Out-Null; Start-Sleep -Milliseconds 600
Enter
Check (Wait { (Test-Path "$home_\Dockt.exe") -and (Test-Path $remover) } 20) "Dockt.exe and Uninstall.exe are in the person's own Programs folder"
Start-Sleep 2; Shot "setup done"
if ((Bar) -ne 0) { Get-CimInstance Win32_Process -Filter "Name='Dockt.exe' OR Name='Dockt-Setup.exe'" | ForEach-Object { "who     $($_.ProcessId) $($_.CommandLine) started by $($_.ParentProcessId) $((Get-Process -Id $_.ParentProcessId -ErrorAction SilentlyContinue).Name)" } }
Check ((Bar) -eq 0) "the bar does not start before the person says so"
Enter
Check (Wait { (Bar) -ne 0 } 15) "the button opens the bar"
Check (Wait { (Asking) -eq 0 }) "and the installer closes"
Check (Wait { -not (TrayShows) } 15) "the taskbar of Windows is put away"
Check ((Get-Process Dockt | Select-Object -First 1).Path -eq "$home_\Dockt.exe") "the bar runs from where it was installed"
Check ((Get-Item $remover).Length -lt 1MB) "the uninstaller is small: $((Get-Item $remover).Length) bytes"
Check ((Value "Uninstall\Dockt" "DisplayName") -eq "Dockt") "Settings > Apps lists it"
Check ((Value "Uninstall\Dockt" "DisplayVersion") -match "^\d+\.\d+\.\d+") "with its version: $(Value 'Uninstall\Dockt' 'DisplayVersion')"
Check ((Value "Uninstall\Dockt" "UninstallString") -eq "`"$remover`"") "and with the way to remove it"
Check ((Value "Run" "Dockt") -eq "`"$home_\Dockt.exe`"") "it starts with Windows, from the installed place"
Check (Test-Path $link) "the Start menu has it"
Check ((New-Object -ComObject WScript.Shell).CreateShortcut($link).TargetPath -eq "$home_\Dockt.exe") "and that opens the installed bar"
Start-Sleep 2; Shot "installed"

# ---- installed again over a running bar, as an update by hand would be
"marked" | Set-Content "$own\mine.txt"
Remove-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" Dockt
$again = Run $Setup "/quiet"
Check ($again -eq 0) "installing again over the running bar works, without a window"
Check (Wait { (Bar) -ne 0 } 15) "the bar is back afterwards"
Check (Wait { -not (TrayShows) } 15) "with the taskbar of Windows away"
Check (Test-Path "$own\mine.txt") "the settings folder is as it was"
Check ($null -eq (Value "Run" "Dockt")) "someone who turned off starting with Windows keeps it off"
Check (@(Get-ChildItem $home_ -Filter "*.exe").Count -eq 2) "no old files are left lying: $((Get-ChildItem $home_).Name -join ', ')"
"x" | Set-Content "$home_\Dockt.exe.new"; Check (Test-Path "$home_\Dockt.exe.new") "the bar may write there, so it can update itself"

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
Check ($null -eq (Value "Uninstall\Dockt" "DisplayName")) "Settings > Apps no longer lists it"
Check (-not (Test-Path $link)) "the Start menu no longer has it"
Check (@(Get-Process Dockt -ErrorAction SilentlyContinue).Count -eq 0) "nothing of it runs"
Check (Test-Path "$own\mine.txt") "the settings stay, because nobody asked to remove them"
Check (TrayShows) "the taskbar still shows"

# ---- without a window from start to end, settings too
$quiet = Run $Setup "/quiet /nostart"
Check ($quiet -eq 0 -and (Test-Path "$home_\Dockt.exe")) "installing without a window"
Check ((Bar) -eq 0) "/nostart leaves the bar closed"
Check ((Value "Run" "Dockt") -eq "`"$home_\Dockt.exe`"") "a first install starts with Windows"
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
$env:SETUP_LANGUAGE = "ar"; $env:SETUP_FOLDER = "$env:TEMP\setup-look"
Start-Process $Setup; Wait { (Asking) -ne 0 } | Out-Null; Start-Sleep 1; Shot "setup arabic"
[W]::PostMessageW((Asking), 0x10, 0, 0) | Out-Null
Check (Wait { (Asking) -eq 0 }) "the window closes when asked"
Check (-not (Test-Path "$env:TEMP\setup-look")) "and closing it installs nothing"

if ($fails) { "$fails FAILED"; exit 1 } else { "all good" }
