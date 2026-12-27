# An old copy of each program is installed, asked to update itself from GitHub the way the task does, and must come out
# as the version the test release names, with the very file that is in the release.
$bad = 0
function Check($what, $ok) { if ($ok) { "ok      $what" } else { "FAILED  $what"; $script:bad++ } }
function Run($file, $arguments) { $p = Start-Process $file $arguments -PassThru; $p.WaitForExit(); $p.ExitCode }
foreach ($line in Get-Content list.txt) {
    $name, $exe = $line -split ' '
    $home_ = "$env:ProgramFiles\$name"
    $key = "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$name"
    $releases = "https://github.com/zBashar/$name/releases/download/test"
    "--- $name"
    Run ".\$name-Old.exe" '/quiet /nostart' | Out-Null
    Check "${name}: the old copy is installed as 0.0.1-test.1" ((Get-ItemProperty $key -ErrorAction SilentlyContinue).DisplayVersion -eq '0.0.1-test.1')
    $told = (Invoke-WebRequest "$releases/$($name.ToLower())-setup.json" -UseBasicParsing).Content
    if ($told -is [byte[]]) { $told = [Text.Encoding]::UTF8.GetString($told) }
    $told = $told | ConvertFrom-Json
    "the release names $($told.version)"
    $code = Run "$home_\Uninstall.exe" '/update'
    Check "${name}: the updater says it updated (10), it said $code" ($code -eq 10)
    Check "${name}: the installed copy is now $($told.version)" ((Get-ItemProperty $key).DisplayVersion -eq $told.version)
    Invoke-WebRequest "$releases/$name-Setup.exe" -OutFile "$name-Setup.exe" -UseBasicParsing
    Check "${name}: the installer in the release has the SHA-256 its list names" ((Get-FileHash "$name-Setup.exe").Hash -eq $told.sha256.ToUpper())
    Check "${name}: the program is no longer the stand-in" ((Get-FileHash "$home_\$exe").Hash -ne (Get-FileHash ".\$name-Old.exe").Hash -and (Get-Item "$home_\$exe").Length -gt 300kb)
    $code = Run "$home_\Uninstall.exe" '/update'
    Check "${name}: asked again, it says it is the newest (0), it said $code" ($code -eq 0)
    Run "$home_\Uninstall.exe" '/remove /quiet /all' | Out-Null
    Start-Sleep 5
    Check "${name}: removed again" (-not (Test-Path "$home_\$exe") -and -not (Test-Path $key))
}
if ($bad) { "$bad FAILED"; exit 1 }
"all good"; exit 0
