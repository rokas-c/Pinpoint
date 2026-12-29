param([string]$Exe = (Join-Path $PWD 'target/release/pinpoint.exe'))
$ErrorActionPreference="Stop"
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class Win{
 [StructLayout(LayoutKind.Sequential)] public struct IconID{public uint size; public IntPtr hwnd;public uint id; public Guid guid;}
 [DllImport("shell32.dll")] public static extern int Shell_NotifyIconGetRect(ref IconID icon,out Box rect);
 public static bool IconExists(IntPtr h){IconID i=new IconID();i.hwnd=h;i.id=1;i.size=(uint)Marshal.SizeOf(i);Box b;return Shell_NotifyIconGetRect(ref i,out b)>=0;}
 [StructLayout(LayoutKind.Sequential)] public struct Box{public int L,T,R,B;}
 [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int cmd);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(long p);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Box b);
 [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h,int id);
 [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, int msg, IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, int msg, IntPtr w, IntPtr l);
 public static Box Rect(IntPtr h){Box b; GetWindowRect(h,out b);return b;}
}
"@
[void][Win]::SetProcessDpiAwarenessContext(-4)
function Send-TestMessage($msg,$wparam=0,$lparam=0){[void][Win]::SendMessageW($hw,$msg,$wparam,$lparam)}
function Invoke-TestClick([int]$x,[int]$y){$p=([math]::Round($x*$s) -bor ([int][math]::Round($y*$s) -shl 16));Send-TestMessage 513 1 ([int]$p); Send-TestMessage 514 0 ([int]$p); Start-Sleep -Milliseconds 200}

if([Win]::FindWindow('Pinpoint.Editor.1','Pinpoint') -ne 0){throw "Quit other Pinpoint instances first"}
$oldLocal=$env:LOCALAPPDATA
# Isolate both the portable folder and the fallback. Changing LOCALAPPDATA
# alone could edit an existing profile beside the executable under test.
$testDir=New-Item -ItemType Directory -Path (Join-Path ([System.IO.Path]::GetTempPath()) "Pinpoint-Test-$([guid]::NewGuid())")
$copy=Join-Path $testDir.FullName "Pinpoint.exe"
Copy-Item -LiteralPath $Exe -Destination $copy
$env:LOCALAPPDATA=$testDir.FullName
$settings=Join-Path $testDir.FullName "PinpointData/profiles.json"
function Start-TestPinpoint {
    $script:proc=Start-Process -FilePath $copy -ArgumentList '--tray' -WindowStyle Hidden -PassThru
    Start-Sleep -Milliseconds 750
    $script:hw=[Win]::FindWindow('Pinpoint.Editor.1','Pinpoint')
    $script:overlay=[Win]::FindWindow('Pinpoint.Overlay.1','Pinpoint reticle')
    if(!$hw -or !$overlay -or $proc.HasExited){throw "Startup failed"}
    if([Win]::IsWindowVisible($hw) -or ![Win]::IsWindowVisible($overlay)){throw "Wrong --tray visibility"}
    "Tray icon found by Windows: $([Win]::IconExists($hw))"
}
function Stop-TestPinpoint {
    if($hw -and !$proc.HasExited){
        [void][Win]::PostMessageW($hw,0x800f,0,0)
        if(!$proc.WaitForExit(3000)){throw "Quit failed"}
    }
}
function Show-TestEditor {
    # Consume the test launcher's initial SW_HIDE before simulating a tray click.
    [void][Win]::ShowWindow($hw,0)
    Send-TestMessage 0x800e 1 0x202
    Start-Sleep -Milliseconds 450
    if(![Win]::IsWindowVisible($hw) -or [Win]::IsIconic($hw)){throw "Tray restore failed"}
    $b=[Win]::Rect($hw);$script:s=($b.R-$b.L)/1080
}
try {
    Start-TestPinpoint
    Send-TestMessage 786 2
    $cfg=Get-Content $settings -Raw|ConvertFrom-Json
    if($cfg.selected -ne 1){throw "Preset was not saved immediately"}
    "Saved selection $($cfg.selected) via background shortcut"
    Show-TestEditor
    Invoke-TestClick 80 220
    Invoke-TestClick 560 394
    Invoke-TestClick 831 505
    Invoke-TestClick 318 320
    Invoke-TestClick 325 140
    Invoke-TestClick 979 40
    Start-Sleep -Milliseconds 300
    if(![Win]::IsIconic($hw) -or ![Win]::IsWindowVisible($overlay)){throw "Minimize failed"}
    Show-TestEditor
    Invoke-TestClick 1032 40
    if([Win]::IsWindowVisible($hw) -or ![Win]::IsWindowVisible($overlay) -or $proc.HasExited){throw "Close to tray failed"}
    $cfg=Get-Content $settings -Raw|ConvertFrom-Json
    "After close, preset=$($cfg.selected), preview=$($cfg.preview)"
    if($cfg.presets[2].design.layers[2].rgb -ne 0xffca35){throw 'Edited ring color was lost'}
    if($cfg.selected -ne 2 -or $cfg.preview -ne 5){throw "Unexpected profile"}
    $before=[Win]::Rect($overlay)
    Stop-TestPinpoint
    Start-TestPinpoint
    $after=[Win]::Rect($overlay)
    if($before.L -ne $after.L -or $before.R -ne $after.R){throw "Reticle size changed after restart"}
    Send-TestMessage 786 2
    $cfg=Get-Content $settings -Raw|ConvertFrom-Json
    if($cfg.selected -ne 3 -or $cfg.preview -ne 5){throw "Saved profile did not load"}
    if($cfg.presets[2].design.layers[2].rgb -ne 0xffca35){throw 'Custom color not restored'}
    "Restart restored last preset, edited color and Rust screenshot"
    Send-TestMessage 786 1
    if([Win]::IsWindowVisible($overlay)){throw "Toggle failed"}
    Show-TestEditor
    Invoke-TestClick 80 696
    Invoke-TestClick 560 592
    if(!$proc.WaitForExit(3000)){throw "Settings quit failed"}
    "Tray actions passed"
} finally {
    try {Stop-TestPinpoint} finally {
        $env:LOCALAPPDATA=$oldLocal
        if(Test-Path -LiteralPath $settings){Remove-Item -LiteralPath $settings}
        if($proc -and $proc.HasExited){Remove-Item -LiteralPath $copy}
    }
}
