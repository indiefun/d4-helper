param([string]$Binary='dist/rust/D4Helper.exe',[string]$Config='dist/rust/desk.json',[int]$Seconds=12)
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
$oldDiagnostic=$env:D4HELPER_DIAGNOSTIC
try{
$exe=(Resolve-Path -LiteralPath $Binary).Path
$cfg=(Resolve-Path -LiteralPath $Config).Path
New-Item -ItemType Directory -Force -Path 'target/measure' | Out-Null
$env:D4HELPER_DIAGNOSTIC=Join-Path $PWD 'target/measure/diagnostic.txt'
$configCopy=Join-Path $PWD 'target/measure/sample.json'
Copy-Item -LiteralPath $cfg -Destination $configCopy -Force
$cfg=$configCopy
if(-not ('D4DryProbe' -as [type])){Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class D4DryProbe {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint id);
 [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
}
"@}
function Get-DryWindow([int]$expected){$handle=[D4DryProbe]::FindWindow('D4HelperDryResident4',$null);[uint32]$owner=0;[void][D4DryProbe]::GetWindowThreadProcessId($handle,[ref]$owner);if($owner -ne $expected){throw 'Dry process mismatch'};return $handle}
function Measure-D4Stage([string]$Name,[int[]]$Ids){$start=Get-Date; $cpu=(Get-Process -Id $Ids | Measure-Object -Property CPU -Sum).Sum; Start-Sleep -Seconds $Seconds; $pset=@(Get-Process -Id $Ids); $elapsed=((Get-Date)-$start).TotalSeconds; $delta=($pset|Measure-Object -Property CPU -Sum).Sum-$cpu
 $out=[ordered]@{name=$Name;seconds=$elapsed;processes=@($pset | ForEach-Object ProcessName);privateMiB=[Math]::Round(($pset | Measure-Object -Property PrivateMemorySize64 -Sum).Sum/1MB,2);workingSetMiB=[Math]::Round(($pset | Measure-Object -Property WorkingSet64 -Sum).Sum/1MB,2);cpuMs=[Math]::Round($delta*1000,2);oneCorePercent=[Math]::Round($delta*100/$elapsed,3);exeMiB=[Math]::Round((Get-Item $exe).Length/1MB,2)}|ConvertTo-Json
 $out | Set-Content -LiteralPath "target/measure/$Name.json"; $out}
function Get-Editor([int]$ownerId){$kids=@(Get-CimInstance Win32_Process -Filter "ParentProcessId = $ownerId" | Where-Object ExecutablePath -eq $exe);if($kids.Count -ne 1){throw "expected 1 child, found $($kids.Count)"};Get-Process -Id $kids[0].ProcessId}
foreach($mode in '--dry-run','--bench'){
 $proc=Start-Process -FilePath $exe -ArgumentList @($mode,'--config',('"'+$cfg+'"')) -WindowStyle Hidden -PassThru
 try{ Start-Sleep -Seconds 4; if($proc.HasExited){throw "Exited $($proc.ExitCode)"};$hw=Get-DryWindow $proc.Id
 if($mode -eq '--dry-run'){$child=Get-Editor $proc.Id;Measure-D4Stage 'rust-editor' @($proc.Id,$child.Id);if(!$child.CloseMainWindow() -or !$child.WaitForExit(5000)){throw 'editor close failed'};Start-Sleep -Seconds 1; Measure-D4Stage 'rust-tray' @($proc.Id)
 $states=@(); foreach($cmd in 21,25,23,25,20){if($cmd -eq 25){$state=[D4DryProbe]::SendMessage($hw,0x8019,0,0).ToInt32();$states+=$state}else{[void][D4DryProbe]::PostMessage($hw,(0x8000+$cmd),0,0);Start-Sleep -Milliseconds 150}}
 if(($states -join ',') -ne '1,17'){throw "Stop/reload expected 1,17. Got $states"}
 Start-Sleep -Seconds 1; $reopen=Get-Editor $proc.Id; if($reopen.Id -eq $child.Id){throw 'editor not recreated'}
 }else{
 $events=[D4DryProbe]::SendMessage($hw,0x801a,0,0).ToInt64()
 Measure-D4Stage 'rust-four' @($proc.Id)
 $delta=[D4DryProbe]::SendMessage($hw,0x801a,0,0).ToInt64()-$events
 Write-Output "Driver simulated $delta input events in measurement interval"
 if($delta -le 0){throw 'No recurring events. Use a config with an enabled repeating action first.'}
 }
 }finally{if(!$proc.HasExited -and $proc.Path -eq $exe){$h=Get-DryWindow $proc.Id;[void][D4DryProbe]::PostMessage($h,0x8016,0,0);if(!$proc.WaitForExit(5000)){throw 'tray quit failed'}}}
}

} finally { $env:D4HELPER_DIAGNOSTIC=$oldDiagnostic; Pop-Location }
