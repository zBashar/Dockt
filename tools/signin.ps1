# How long after a sign-in our programs are there. A second person is made on this machine, all four programs are
# installed for them, and they sign in for real (over Remote Desktop to the machine itself), several times.
# -Early: the installers are of the versions that start by themselves at the sign-in.
param([string]$Folder = "setups", [int]$Times = 3, [switch]$Early)
$ErrorActionPreference = "Continue"
$fails = 0; $apps = "Dockt", "Typt", "Snipt", "Kept"
function Check($ok, $what) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:fails++ } }
function Ours { (Get-Process dockt, typt, snipt, kept -ErrorAction SilentlyContinue | Sort-Object Id | ForEach-Object { "$($_.ProcessName.ToLower()) $($_.Id)" }) -join ", " }
$at = "C:\signin"; New-Item -ItemType Directory -Force $at | Out-Null
icacls $at /grant "*S-1-5-32-545:(OI)(CI)F" | Out-Null
Copy-Item "$Folder\*-Setup.exe" $at
$csc = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
& $csc /nologo /target:winexe /out:$at\signin.exe tools\signin.cs
$word = "Aa1!" + [guid]::NewGuid().ToString("N").Substring(0, 12)
New-LocalUser -Name guest1 -Password (ConvertTo-SecureString $word -AsPlainText -Force) -PasswordNeverExpires | Out-Null
Add-LocalGroupMember -Group Administrators -Member guest1
$ts = "HKLM:\SYSTEM\CurrentControlSet\Control\Terminal Server"
Set-ItemProperty $ts fDenyTSConnections 0; Set-ItemProperty "$ts\WinStations\RDP-Tcp" UserAuthentication 0
Set-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System" EnableLUA 1
New-Item "HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE" -Force | Out-Null; Set-ItemProperty "HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE" DisablePrivacyExperience 1
Start-Service TermService
New-Item "HKCU:\Software\Microsoft\Terminal Server Client" -Force | Out-Null
Set-ItemProperty "HKCU:\Software\Microsoft\Terminal Server Client" AuthenticationLevelOverride 0 -Type DWord
cmdkey /generic:TERMSRV/127.0.0.2 /user:"$env:COMPUTERNAME\guest1" /pass:$word | Out-Null
# What the person's first sign-in does: the four installers.
Set-Content "$at\first.ps1" @'
foreach ($n in "Dockt","Typt","Snipt","Kept") { $p = Start-Process "C:\signin\$n-Setup.exe" "/quiet","/nostart","/default" -PassThru; $p.WaitForExit(120000) | Out-Null; "$n $($p.ExitCode)" | Add-Content C:\signin\first.log }
Start-Process "$env:ProgramFiles\Kept\Kept.exe" "--wait"; Start-Sleep 20
Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run | Out-String -Width 200 | Add-Content C:\signin\first.log
"done" | Set-Content C:\signin\first.txt
'@
function Shot($name) {
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object Drawing.Bitmap $s.Width, $s.Height
  [Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg)
  "SHOT $name " + [Convert]::ToBase64String($m.ToArray())
}
function SignIn { Start-Process mstsc "/v:127.0.0.2","/w:1280","/h:800" }
function SignOut {
  $line = (quser 2>$null | Select-String guest1); if ($line) { $id = ([regex]"\s(\d+)\s").Match($line.ToString()).Groups[1].Value; logoff $id }
  Get-Process mstsc -ErrorAction SilentlyContinue | Stop-Process -Force
  foreach ($n in 1..60) { if (-not (quser 2>$null | Select-String guest1)) { break }; Start-Sleep 1 }; Start-Sleep 8
}
$me = "$env:COMPUTERNAME\guest1"
$who = New-ScheduledTaskPrincipal -UserId $me -LogonType Interactive -RunLevel Highest
$when = New-ScheduledTaskTrigger -AtLogOn -User $me
$how = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -Priority 4
Register-ScheduledTask first -Principal $who -Trigger $when -Settings $how -Action (New-ScheduledTaskAction -Execute powershell -Argument "-ExecutionPolicy Bypass -WindowStyle Hidden -File C:\signin\first.ps1") | Out-Null
SignIn
foreach ($n in 1..240) { if (Test-Path "$at\first.txt") { break }; if ($n -eq 25) { Shot "first" }; Start-Sleep 1 }
Get-Content "$at\first.log" -ErrorAction SilentlyContinue
if (-not (Test-Path "$at\first.txt")) { "FAILED  the first sign-in did not come"; Shot "stuck"; quser; exit 1 }
SignOut
Unregister-ScheduledTask first -Confirm:$false
Get-ScheduledTask | Where-Object TaskName -match "Dockt|Typt|Snipt|Kept" | Select-Object TaskName, State | Out-String
$low = New-ScheduledTaskPrincipal -UserId $me -LogonType Interactive
Register-ScheduledTask look -Principal $low -Trigger $when -Settings $how -Action (New-ScheduledTaskAction -Execute "$at\signin.exe") | Out-Null
foreach ($n in 1..$Times) {
  Remove-Item "$at\look.txt" -ErrorAction SilentlyContinue
  SignIn
  foreach ($t in 1..110) { if (Test-Path "$at\look.txt") { break }; if ($t -in 6, 30) { Shot "sign-in-$n-$t" }; Start-Sleep 1 }
  "== sign-in $n"; Get-Content "$at\look.txt" -ErrorAction SilentlyContinue
  Get-Content "C:\Users\guest1\AppData\Local\Dockt\start.txt" -ErrorAction SilentlyContinue | ForEach-Object { "ok   start: $_" }
  if ($n -eq $Times -and $Early) {
    # An update writes the task anew while the program it started runs: the program must not be ended by that.
    $before = Ours; foreach ($p in $apps) { Start-Process "$at\$p-Setup.exe" "/machine","/quiet","/keep" -Wait }; Start-Sleep 25
    # Dockt starts anew by itself when its file was replaced; the other three stay as they are until they are asked.
    $others = { param($all) ($all -split ", " | Where-Object { $_ -notmatch "dockt" }) -join ", " }
    Check ((& $others $before) -ne "" -and (& $others (Ours)) -eq (& $others $before) -and (Ours) -match "dockt") "an update ends none of the running programs: $before / $(Ours)"
  }
  SignOut
}
if ($Early) {
  # Whoever does not want a program to start with Windows is not given it by the task either.
  reg load HKU\guest1 C:\Users\guest1\NTUSER.DAT | Out-Null
  $w = "HKU\guest1\Software\Microsoft\Windows\CurrentVersion"
  reg add "$w\Explorer\StartupApproved\Run" /v Dockt /t REG_BINARY /d 030000000000000000000000 /f | Out-Null
  reg delete "$w\Run" /v Snipt /f | Out-Null
  reg query "$w\Run"
  [gc]::Collect(); reg unload HKU\guest1 | Out-Null
  Remove-Item "$at\look.txt" -ErrorAction SilentlyContinue
  SignIn; foreach ($t in 1..110) { if (Test-Path "$at\look.txt") { break }; Start-Sleep 1 }
  $now = Ours; "== with Dockt and Snipt switched off"; Get-Content "$at\look.txt"
  Check ($now -match "typt" -and $now -match "kept" -and $now -notmatch "dockt|snipt") "what is switched off stays off: $now"
  SignOut
}
exit $fails
