# Dockt as the shell of Windows. A second person is made on this machine, Dockt is installed for them and put in the
# place of Windows' desktop, and they sign in for real (over Remote Desktop to the machine itself).
param([string]$Setup = "build\Dockt-Setup.exe", [string]$With = "--shell")
$ErrorActionPreference = "Continue"
$at = "C:\shell"; New-Item -ItemType Directory -Force $at | Out-Null
icacls $at /grant "*S-1-5-32-545:(OI)(CI)F" | Out-Null
Copy-Item $Setup $at; Copy-Item tools\shell-probe.ps1 $at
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
Set-Content "$at\with.txt" $With
Set-Content "$at\first.ps1" @'
$p = Start-Process C:\shell\Dockt-Setup.exe "/quiet","/nostart","/default","/whole" -PassThru; $p.WaitForExit(120000) | Out-Null; "setup $($p.ExitCode)" | Add-Content C:\shell\first.log
$key = "HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon"
# The installer's third box has written the value: Dockt in place of Windows' desktop.
"shell value: $((Get-ItemProperty $key).Shell)" | Add-Content C:\shell\first.log
# Two things that start with Windows: one by the list in the registry, one by the Startup folder.
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" probe 'cmd.exe /c echo list>>C:\shell\ran.txt'
Set-Content "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Startup\probe.cmd" 'echo folder>>C:\shell\ran.txt'
"done" | Set-Content C:\shell\first.txt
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
Register-ScheduledTask first -Principal $who -Trigger $when -Settings $how -Action (New-ScheduledTaskAction -Execute powershell -Argument "-ExecutionPolicy Bypass -WindowStyle Hidden -File C:\shell\first.ps1") | Out-Null
SignIn
foreach ($n in 1..240) { if (Test-Path "$at\first.txt") { break }; Start-Sleep 1 }
Get-Content "$at\first.log" -ErrorAction SilentlyContinue
if (-not (Test-Path "$at\first.txt")) { "FAILED  the first sign-in did not come"; Shot "stuck"; quser; exit 1 }
SignOut
Unregister-ScheduledTask first -Confirm:$false
$low = New-ScheduledTaskPrincipal -UserId $me -LogonType Interactive
Register-ScheduledTask probe -Principal $low -Trigger $when -Settings $how -Action (New-ScheduledTaskAction -Execute powershell -Argument "-ExecutionPolicy Bypass -WindowStyle Hidden -File C:\shell\shell-probe.ps1") | Out-Null
foreach ($phase in 1..4) {
  Remove-Item "$at\probe.txt", "$at\ran.txt" -ErrorAction SilentlyContinue
  Set-Content "$at\phase.txt" $phase
  if ($phase -eq 3) { Set-Content "C:\Users\guest1\AppData\Local\Dockt\shell.txt" "9.0.0 2" }
  if ($phase -eq 4) { Set-Content "C:\Users\guest1\AppData\Local\Dockt\shell.txt" "9.0.0 0" }
  SignIn
  foreach ($t in 1..300) { if (Test-Path "$at\probe.txt") { break }; if ($t -eq 10) { Shot "outside-$phase" }; Start-Sleep 1 }
  SignOut
}
"== what the probe saw"; Get-Content "$at\probe.log" -ErrorAction SilentlyContinue
Get-Content "C:\Users\guest1\AppData\Local\Dockt\start.txt" -ErrorAction SilentlyContinue | ForEach-Object { "start: $_" }
Get-Content "C:\Users\guest1\AppData\Local\Dockt\crash.txt" -ErrorAction SilentlyContinue | ForEach-Object { "crash: $_" }
Get-ChildItem "C:\Users\guest1\AppData\Local\Dockt\shell*.txt" | ForEach-Object { "$($_.Name): $(Get-Content $_.FullName)" }
Get-ChildItem "$at\*.jpg" | ForEach-Object { "SHOT $($_.BaseName) " + [Convert]::ToBase64String([IO.File]::ReadAllBytes($_.FullName)) }
exit 0
