# Run on a dedicated, interactive test desktop. No user settings are loaded.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Use the Windows desktop workflow for this test.' }
Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class FixtureWindows {
    [StructLayout(LayoutKind.Sequential)] public struct Box { public int L,T,R,B; }
    [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr h,IntPtr dc);
    [DllImport("gdi32.dll")] public static extern bool BitBlt(IntPtr dest,int x,int y,int w,int h,IntPtr source,int sx,int sy,uint op);
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int cmd);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out Box b);
    [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h,int msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,int msg,IntPtr w,IntPtr l);
    public static Box Rect(IntPtr h){ Box b; GetWindowRect(h,out b); return b; }
}
"@
[void][FixtureWindows]::SetProcessDpiAwarenessContext(-4)
$env:LOCALAPPDATA = Join-Path $env:RUNNER_TEMP ([guid]::NewGuid().ToString())
$app = New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP ([guid]::NewGuid().ToString()))
$exe = Join-Path $app.FullName 'Pinpoint.exe'
Copy-Item -LiteralPath "$PWD\target\release\pinpoint.exe" -Destination $exe
$fixture = [Windows.Forms.Form]::new()
$fixture.Text = 'Pinpoint test'
$fixture.FormBorderStyle = 'None'
$fixture.StartPosition = 'Manual'
$fixture.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$fixture.BackColor = [Drawing.Color]::FromArgb(24,56,200)
$fixture.Show()
$fixture.Refresh()
function Wait-Editor([int]$ms) {
    $end = [DateTime]::Now.AddMilliseconds($ms)
    while ([DateTime]::Now -lt $end) {
        [Windows.Forms.Application]::DoEvents()
        Start-Sleep -Milliseconds 10
    }
}
function Start-Editor {
    $script:proc = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru
    Wait-Editor 1200
    $script:hw = [FixtureWindows]::FindWindow('Pinpoint.Editor.1','Pinpoint')
    $script:overlay = [FixtureWindows]::FindWindow('Pinpoint.Overlay.1','Pinpoint reticle')
    if ($hw -eq 0 -or $overlay -eq 0) { throw 'Missing app windows' }
    [void][FixtureWindows]::ShowWindow($hw,9)
    [void][FixtureWindows]::SetForegroundWindow($hw)
    Wait-Editor 500
    $b = [FixtureWindows]::Rect($hw)
    $script:scale = ($b.R - $b.L) / 1080
    Write-Output "Window $($b.L) $($b.T) $($b.R) $($b.B), scale: $scale. Editor focused: $([FixtureWindows]::GetForegroundWindow() -eq $hw)"
}
function Stop-Editor {
    if ($hw -ne 0) {
        [void][FixtureWindows]::PostMessageW($hw,0x800f,0,0)
        if (!$proc.WaitForExit(3000)) { throw 'App did not close' }
    }
}
function Invoke-Click([int]$x,[int]$y) {
    $p = [int]([int][math]::Round($x*$scale) -bor ([int][math]::Round($y*$scale) -shl 16))
    [void][FixtureWindows]::SendMessageW($hw,513,1,$p)
    [void][FixtureWindows]::SendMessageW($hw,514,0,$p)
    Wait-Editor 450
}
function Test-Center([int]$x,[int]$y) {
    Wait-Editor 450
    $b = [FixtureWindows]::Rect($overlay)
    $cx = ($b.L + $b.R)/2
    $cy = ($b.T + $b.B)/2
    $visible = [FixtureWindows]::IsWindowVisible($overlay)
    Write-Output "Expected $x,$y observed $cx,$cy (visible $visible)"
    if (!$visible -or $x -ne $cx -or $y -ne $cy) { throw 'Wrong reticle position' }
}
function Get-TintSample {
    $b = [FixtureWindows]::Rect($hw)
    $bitmap = [Drawing.Bitmap]::new(1,1)
    $g = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $src = [FixtureWindows]::GetDC(0)
        $dst = $g.GetHdc()
        try {
            if (![FixtureWindows]::BitBlt($dst,0,0,1,1,$src,[int]($b.L+433*$scale),[int]($b.T+50*$scale),0x40CC0020)) {throw 'Sampling failed'}
        } finally {
            $g.ReleaseHdc($dst)
            [void][FixtureWindows]::ReleaseDC(0,$src)
        }
        return $bitmap.GetPixel(0,0)
    } finally { $g.Dispose(); $bitmap.Dispose() }
}
try {
    Start-Editor
    # Confirm the first-run gallery before checking the live overlay.
    Invoke-Click 728 535
    $display = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    Test-Center ([math]::Floor($display.Width/2)) ([math]::Floor($display.Height/2))
    $blue = Get-TintSample
    $fixture.BackColor = [Drawing.Color]::FromArgb(202,60,24)
    $fixture.Refresh()
    Wait-Editor 700
    $red = Get-TintSample
    Write-Output "Glass samples $blue then $red"
    [void][FixtureWindows]::SendMessageW($hw,786,1,0)
    Wait-Editor 700
    Write-Output "After toggle visible: $([FixtureWindows]::IsWindowVisible($overlay))"
    Stop-Editor
    $path = Join-Path $app.FullName 'PinpointData\profiles.json'
    if (Test-Path (Join-Path $env:LOCALAPPDATA 'Pinpoint\profiles.json')) { throw 'Unexpected AppData save' }
    if (!(Test-Path $path)){throw "No profile, exit code $($proc.ExitCode)"}
    $cfg = Get-Content $path -Raw | ConvertFrom-Json
    if ($cfg.enabled -or $cfg.preview -ne 0) { throw 'Unexpected defaults or settings' }
    $cfg.enabled = $true
    $cfg.target = @{id=(Get-Process -Id $pid).Path.ToLowerInvariant();name='Fixture'}
    $cfg | ConvertTo-Json -Depth 20 | Set-Content $path
    Start-Editor
    if ([FixtureWindows]::IsWindowVisible($overlay)) { throw 'Reticle visible above editor in app mode' }
    [void][FixtureWindows]::ShowWindow($hw,6)
    $fixture.Activate()
    [void][FixtureWindows]::SetForegroundWindow($fixture.Handle)
    $fixture.Bounds = [Drawing.Rectangle]::new(100,100,600,400)
    Wait-Editor 300
    if ([FixtureWindows]::GetForegroundWindow() -ne $fixture.Handle) { throw 'Test window could not take focus' }
    Test-Center 400 300
    $fixture.Location = [Drawing.Point]::new(250,160)
    Test-Center 550 360
    [void][FixtureWindows]::ShowWindow($hw,9)
    [void][FixtureWindows]::SetForegroundWindow($hw)
    Wait-Editor 450
    if ([FixtureWindows]::IsWindowVisible($overlay)) { throw 'Reticle remained visible after switching' }
    Write-Output "Restored: $([FixtureWindows]::IsWindowVisible($hw)), focused: $([FixtureWindows]::GetForegroundWindow() -eq $hw)"
    Invoke-Click 600 40
    Invoke-Click 357 189
    Test-Center ([math]::Floor($display.Width/2)) ([math]::Floor($display.Height/2))
    if ($blue.B -ge 200 -or $red.R -ge 202 -or $blue.B -le $red.B -or $red.R -le $blue.R) { throw 'No background transmission' }
} finally {
    Stop-Editor
    $fixture.Close()
    $fixture.Dispose()
}
