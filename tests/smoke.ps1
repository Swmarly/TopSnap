$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path "$PSScriptRoot\..\target\release\topsnap.exe").Path
if (Get-Process topsnap -ErrorAction SilentlyContinue) { throw 'Exit TopSnap before running this test.' }
if (-not ('TopSnapProbe' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class TopSnapProbe {
    [StructLayout(LayoutKind.Sequential)]
    struct LastInput { public uint size, time; }
    [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LastInput input);
    public static uint Idle(){
        LastInput input = new LastInput {size=8};
        if (!GetLastInputInfo(ref input)) throw new Exception();
        return unchecked((uint)Environment.TickCount - input.time);
    }
    [DllImport("user32.dll", EntryPoint="SystemParametersInfoW")]
    static extern bool Read(uint code,uint arg,out int value,uint flags);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)]
    public static extern IntPtr FindWindow(string name,string title);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hwnd,uint msg,IntPtr word,IntPtr param);
    public static string State(){
        string state="";
        foreach(uint code in new uint[]{144,140,130,142}){
            int value;
            if(!Read(code,0,out value,0)) throw new Exception();
            state+=value;
        }
        return state;
    }
}
"@
}
function Assert-State($expected) {
    $actual = [TopSnapProbe]::State()
    if ($actual -ne $expected) { throw "Expected $expected, observed $actual" }
}
function Start-TestApp {
    Start-Process $exe -WindowStyle Hidden -PassThru
}
function Send-TestCommand($message) {
    $window = [TopSnapProbe]::FindWindow('TopSnap.Tray.v1','TopSnap')
    if ($window -eq [IntPtr]::Zero -or ![TopSnapProbe]::PostMessage($window,$message,[IntPtr]::Zero,[IntPtr]::Zero)) { throw 'Tray window unavailable' }
    Start-Sleep -Milliseconds 400
}
$before = [TopSnapProbe]::State()
$active = '011' + $before.Substring(3)
"DockMoving, DragFromMaximize, WinArranging, SnapSizing: $before -> $active -> $before"
try {
    $app = Start-TestApp
    Start-Sleep -Seconds 1
    Assert-State $active
    $duplicate = Start-TestApp
    if (!$duplicate.WaitForExit(2000) -or $duplicate.ExitCode -ne 0) { throw 'Duplicate instance failed' }
    Send-TestCommand 32771
    Assert-State $before
    Send-TestCommand 32771
    Assert-State $active
    $instances = @(Get-Process topsnap)
    if ($instances.Count -ne 2) { throw 'Expected tray and recovery processes' }
    $cpu = ($instances | Measure-Object CPU -Sum).Sum
    Start-Sleep -Seconds 5
    "Milliseconds since last input: $([TopSnapProbe]::Idle())"
    $instances | ForEach-Object { $_.Refresh() }
    $instances | Select-Object Id,WorkingSet64,PrivateMemorySize64,CPU
    "CPU seconds in 5 seconds: $(( $instances | Measure-Object CPU -Sum).Sum - $cpu)"
    Send-TestCommand 16
    if (!$app.WaitForExit(2000)) { throw 'Exit failed' }
    Assert-State $before
    $app = Start-TestApp
    Start-Sleep -Seconds 1
    Assert-State $active
    $app.Kill()
    $app.WaitForExit()
    Start-Sleep -Milliseconds 800
    Assert-State $before
    'PASS: duplicate, disable, re-enable, exit, forced tray termination'
} finally {
    if ($app -and !$app.HasExited) { $app.Kill(); $app.WaitForExit() }
    Start-Sleep -Milliseconds 500
    $reset = Start-Process $exe -ArgumentList '--reset' -WindowStyle Hidden -PassThru -Wait
    if ($reset.ExitCode -ne 0) { throw 'Reset failed' }
    Assert-State $before
}
