param([string]$Binary=(Join-Path $PSScriptRoot '..\dist\rust\D4Helper.exe'),[switch]$SkipDesktop)
$ErrorActionPreference='Stop'
$exe=(Resolve-Path -LiteralPath $Binary).Path
$dir=Split-Path -Parent $exe
$check=Join-Path (Split-Path -Parent $PSScriptRoot) ('target\smoke\'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $check | Out-Null
$oldDiagnostic=$env:D4HELPER_DIAGNOSTIC
$env:D4HELPER_DIAGNOSTIC=Join-Path $check 'diagnostic.txt'
function Invoke-HelperCheck([string[]]$Checks){
    $p=Start-Process -FilePath $exe -ArgumentList $Checks -WindowStyle Hidden -PassThru -WorkingDirectory $check
    if (!$p.WaitForExit(20000)) { if ($p.Path -eq $exe) { Stop-Process -Id $p.Id }; throw 'Check timeout' }
    if ($p.ExitCode -ne 0) {throw "Smoke failed ($($p.ExitCode)): $(Get-Content -LiteralPath $env:D4HELPER_DIAGNOSTIC -ErrorAction SilentlyContinue)"}
}
try {
    $local=Join-Path $dir 'desk.json'
    $before=(Get-FileHash -LiteralPath $local).Hash
    $zip=Join-Path $dir 'D4Helper.zip'
    $unzipped=Join-Path $check 'unpacked'
    Expand-Archive -LiteralPath $zip -DestinationPath $unzipped
    if (((Get-ChildItem -LiteralPath $unzipped -Force -Name | Sort-Object) -join '|') -ne 'D4Helper.exe|desk.json|VERSION') {throw 'Unexpected archive contents'}
    foreach($file in 'VERSION','D4Helper.exe'){if((Get-FileHash -LiteralPath (Join-Path $unzipped $file)).Hash -ne (Get-FileHash -LiteralPath (Join-Path $dir $file)).Hash){throw "Incorrect archive entry: $file"}}
    Invoke-HelperCheck @('--config','default.json','--default')
    if ((Get-FileHash -LiteralPath (Join-Path $check 'default.json')).Hash -ne (Get-FileHash -LiteralPath (Join-Path $unzipped 'desk.json')).Hash){throw 'Portable config is not factory default'}
    Invoke-HelperCheck @('--config','unpacked\desk.json','--check','report.json')
    $report=Get-Content -LiteralPath (Join-Path $check 'report.json') -Encoding utf8 -Raw | ConvertFrom-Json
    $starter=Get-Content -LiteralPath (Join-Path $unzipped 'desk.json') -Encoding utf8 -Raw | ConvertFrom-Json
    $examples=$starter.plans[0].binds
    if (!$report.dry -or $report.plans -ne 1 -or $report.bindings -ne 3 -or $report.events.Count -or
        ($examples.hot -join ',') -ne '112,113,114' -or ($examples.rows.mode -join ',') -ne 'Repeat,Hold,Once' -or
        @($examples | Where-Object on).Count) {throw 'Expected three disabled starter examples'}
    $existing=Join-Path $check 'existing.json'
    $starter.plans[0].name='Keep my plan'
    $starter | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath $existing -Encoding utf8
    $customHash=(Get-FileHash -LiteralPath $existing).Hash
    $guard=Start-Process -FilePath $exe -ArgumentList @('--config','existing.json','--default') -WindowStyle Hidden -PassThru -WorkingDirectory $check
    if (!$guard.WaitForExit(10000) -or $guard.ExitCode -ne 1) {throw 'Refusal to overwrite existing settings expected'}
    Invoke-HelperCheck @('--config','existing.json','--check','existing-report.json')
    if ((Get-FileHash -LiteralPath $existing).Hash -ne $customHash) {throw 'Existing workspace was overwritten'}
    if (!$SkipDesktop) {
        Invoke-HelperCheck @('--editor','0','--dry-run','--config','default.json','--screenshot','editor.png')
        if((Get-Item -LiteralPath (Join-Path $check 'editor.png')).Length -lt 10000){throw 'Editor did not render'}
    }
    if ((Get-FileHash -LiteralPath $local).Hash -ne $before) {throw 'Local configuration changed during check'}
    Write-Output "Archive, starter examples, configuration preservation and dry run passed. Report: $check"
} finally { $env:D4HELPER_DIAGNOSTIC=$oldDiagnostic }
