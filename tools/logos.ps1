# A program shows the sign Windows shows for it, in the search and in the dock, also where Dockt has a drawing of an older
# logo. A made-up program with the file name of a known one and a new sign of its own: light letters on a dark blue tile.
param([string]$Exe = ".\Dockt.exe", [string]$Old)
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class L {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  public static int[] Where(IntPtr h) { R r; GetWindowRect(h, out r); return new int[] { r.l, r.t, r.r, r.b }; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
[L]::SetProcessDPIAware() | Out-Null; $fails = 0; $none = [IntPtr]::Zero; $env:DOCKT_QUIET = "1"
New-Item -ItemType Directory -Force shots, "C:\Test Pro" | Out-Null
# The sign, as one large and one small picture in an icon file.
$parts = foreach ($side in 256, 48) {
  $b = [Drawing.Bitmap]::new($side, $side); $g = [Drawing.Graphics]::FromImage($b); $g.SmoothingMode = "AntiAlias"; $g.TextRenderingHint = "AntiAlias"
  $k = $side / 256.0; $path = [Drawing.Drawing2D.GraphicsPath]::new(); $d = 90 * $k; $e = $side - 1 - $d
  $path.AddArc(0, 0, $d, $d, 180, 90); $path.AddArc($e, 0, $d, $d, 270, 90); $path.AddArc($e, $e, $d, $d, 0, 90); $path.AddArc(0, $e, $d, $d, 90, 90); $path.CloseFigure()
  $g.FillPath([Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(0, 0, 91)), $path)
  $g.DrawString("Pr", [Drawing.Font]::new("Arial", [single](110 * $k), [Drawing.FontStyle]::Bold, [Drawing.GraphicsUnit]::Pixel), [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(153, 153, 255)), [single](50 * $k), [single](62 * $k))
  $m = [IO.MemoryStream]::new(); $b.Save($m, [Drawing.Imaging.ImageFormat]::Png); , $m.ToArray()
}
$w = [IO.BinaryWriter]::new([IO.File]::Create("$PWD\sign.ico")); $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]2); $at = 38
foreach ($i in 0, 1) { $s = @(0, 48)[$i]; $w.Write([byte]$s); $w.Write([byte]$s); $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$parts[$i].Length); $w.Write([uint32]$at); $at += $parts[$i].Length }
foreach ($p in $parts) { $w.Write([byte[]]$p) }; $w.Close()
[IO.File]::WriteAllText("$PWD\pro.cs", 'using System.Windows.Forms; static class P { [System.STAThread] static void Main() { Application.Run(new Form { Text = "Test Pro", Width = 500, Height = 300 }); } }')
$file = "C:\Test Pro\Adobe Premiere Pro.exe"
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe "/win32icon:$PWD\sign.ico" "/out:$file" /r:System.Windows.Forms.dll "$PWD\pro.cs"
$link = (New-Object -ComObject WScript.Shell).CreateShortcut("$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Zebra Pro.lnk"); $link.TargetPath = $file; $link.Save(); Start-Sleep 8
"in Windows' list: $((Get-StartApps | Where-Object Name -eq 'Zebra Pro').AppID)"
# How many points of the new sign's letters and of the old logo's pink are in a part of the screen.
function Seen($name, $l, $t, $r, $b) {
  $p = [Drawing.Bitmap]::new($r - $l, $b - $t); [Drawing.Graphics]::FromImage($p).CopyFromScreen($l, $t, 0, 0, $p.Size); $p.Save("$PWD\shots\logos-$name.png")
  $m = [IO.MemoryStream]::new(); $p.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg); Write-Host ("LOOK $name " + ([Convert]::ToBase64String($m.ToArray()) -replace "(.{40})", '$1.'))
  $new = 0; $pink = 0
  for ($y = 0; $y -lt $p.Height; $y++) { for ($x = 0; $x -lt $p.Width; $x++) { $c = $p.GetPixel($x, $y)
    if ([Math]::Abs($c.R - 153) -lt 24 -and [Math]::Abs($c.G - 153) -lt 24 -and $c.B -gt 230) { $new++ } elseif ([Math]::Abs($c.R - 233) -lt 24 -and [Math]::Abs($c.G - 118) -lt 24 -and [Math]::Abs($c.B - 185) -lt 24) { $pink++ } } }
  $new, $pink
}
function Look-At($exe, $name) {
  $env:DOCKT_FOLDER = "$PWD\logos-$name"; New-Item -ItemType Directory -Force $env:DOCKT_FOLDER | Out-Null
  [IO.File]::WriteAllText("$env:DOCKT_FOLDER\settings.txt", "dark=1`r`ndock=1`r`ncursors=0`r`nlook=Windows`r`n")
  [L]::SetCursorPos(20, 400) | Out-Null; $app = Start-Process $file -PassThru; Start-Process $exe; Start-Sleep 7
  $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $dock = Seen "$name-dock" 0 ($s.Height - 110) $s.Width $s.Height
  [L]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); [L]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero); Start-Sleep 2
  [Windows.Forms.SendKeys]::SendWait("zebra"); Start-Sleep 3
  $r = [L]::Where([L]::FindWindowW("DocktFind", [NullString]::Value)); $find = Seen "$name-search" $r[0] $r[1] $r[2] $r[3]
  foreach ($one in @("search", $find), @("dock", $dock)) {
    $ok = $one[1][0] -ge 12 -and $one[1][1] -lt 5
    "$(if ($name -eq 'before') { '        before' } elseif ($ok) { 'ok      now' } else { 'FAILED  now' }) $($one[0]): $($one[1][0]) points of the program's own sign, $($one[1][1]) of the old drawing"
    if ($name -eq "now" -and -not $ok) { $script:fails++ }
  }
  [L]::PostMessageW([L]::FindWindowW("Dockt", [NullString]::Value), 0x10, $none, $none) | Out-Null; Start-Sleep 2; Get-Process Dockt -ErrorAction SilentlyContinue | Stop-Process -Force; $app | Stop-Process -Force
}
if ($Old) { Look-At $Old "before" }; Look-At $Exe "now"
"$fails failed"; if ($fails) { exit 1 }
