# Gives this machine a second screen that is not there, from a free driver. Used by the checks that need two.
New-Item -ItemType Directory -Force C:\VirtualDisplayDriver, "$PWD\vdd" | Out-Null
[IO.File]::WriteAllText("C:\VirtualDisplayDriver\vdd_settings.xml", "<?xml version='1.0' encoding='utf-8'?><vdd_settings><monitors><count>1</count></monitors><gpu><friendlyname>default</friendlyname></gpu><global><g_refresh_rate>60</g_refresh_rate></global><resolutions><resolution><width>5120</width><height>1440</height><refresh_rate>60</refresh_rate></resolution><resolution><width>2560</width><height>1440</height><refresh_rate>60</refresh_rate></resolution><resolution><width>1920</width><height>1080</height><refresh_rate>60</refresh_rate></resolution></resolutions></vdd_settings>")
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
