param([string]$Binary=(Join-Path $PSScriptRoot '..\dist\rust\D4Helper.exe'),[switch]$SkipDesktop)
$ErrorActionPreference='Stop'
$source=(Resolve-Path -LiteralPath $Binary).Path
$dir=Split-Path -Parent $source
$check=Join-Path (Split-Path -Parent $PSScriptRoot) ('target\smoke\'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $check | Out-Null
$oldDiagnostic=$env:D4HELPER_DIAGNOSTIC
$env:D4HELPER_DIAGNOSTIC=Join-Path $check 'diagnostic.txt'
$install=Join-Path $check 'standalone'
$exe=Join-Path $install 'D4Helper.exe'
function Invoke-HelperCheck([string[]]$Checks, [int]$ExpectedExit=0){
    $p=Start-Process -FilePath $exe -ArgumentList $Checks -WindowStyle Hidden -PassThru -WorkingDirectory $check
    if (!$p.WaitForExit(20000)) { if ($p.Path -eq $exe) { Stop-Process -Id $p.Id }; throw 'Check timeout' }
    if ($p.ExitCode -ne $ExpectedExit) {throw "Smoke failed ($($p.ExitCode)): $(Get-Content -LiteralPath $env:D4HELPER_DIAGNOSTIC -ErrorAction SilentlyContinue)"}
}
function Get-ConfigHash([string]$Path){
    if (Test-Path -LiteralPath $Path) { (Get-FileHash -LiteralPath $Path).Hash }
}
try {
    $local=Join-Path $dir 'desk.json'
    $before=Get-ConfigHash $local
    New-Item -ItemType Directory -Path $install | Out-Null
    Copy-Item -LiteralPath $source -Destination $exe
    if ((Get-ChildItem -LiteralPath $install -Force -Name) -cne 'D4Helper.exe') {throw 'Expected a standalone executable'}
    $version=(Get-Content -LiteralPath (Join-Path $PSScriptRoot '..\VERSION') -Raw).Trim()
    if ((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -cne $version) {throw 'Unexpected embedded product version'}

    # Launch from another working directory. Configuration belongs next to the EXE.
    $config=Join-Path $install 'desk.json'
    if ($SkipDesktop) {
        Invoke-HelperCheck @('--default')
    } else {
        Invoke-HelperCheck @('--editor','0','--dry-run','--screenshot','editor.png')
        if((Get-Item -LiteralPath (Join-Path $check 'editor.png')).Length -lt 10000){throw 'Editor did not render'}
    }
    Invoke-HelperCheck @('--check','report.json')
    $report=Get-Content -LiteralPath (Join-Path $check 'report.json') -Encoding utf8 -Raw | ConvertFrom-Json
    $starter=Get-Content -LiteralPath $config -Encoding utf8 -Raw | ConvertFrom-Json
    $examples=$starter.plans[0].binds
    if (!$report.dry -or $report.plans -ne 1 -or $report.bindings -ne 3 -or $report.events.Count -or
        ($examples.hot -join ',') -ne '112,113,114' -or ($examples.rows.mode -join ',') -ne 'Repeat,Hold,Once' -or
        @($examples | Where-Object on).Count) {throw 'Expected three disabled starter examples'}

    # Install over an existing workspace and verify a byte-for-byte unchanged configuration.
    $starter.plans[0].name='Keep my plan'
    $starter.plans[0].binds[0].hot=117
    $starter | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath $config -Encoding utf8
    $customHash=Get-ConfigHash $config
    Copy-Item -LiteralPath $source -Destination $exe -Force
    if ((Get-ConfigHash $config) -ne $customHash) {throw 'Upgrade replaced the existing workspace'}
    Invoke-HelperCheck @('--default') -ExpectedExit 1
    if (!$SkipDesktop) { Invoke-HelperCheck @('--editor','0','--dry-run','--screenshot','updated.png') }
    Invoke-HelperCheck @('--check','existing-report.json')
    if ((Get-ConfigHash $config) -ne $customHash) {throw 'Startup modified the existing workspace'}
    if ((Get-ConfigHash $local) -ne $before) {throw 'Local configuration changed during check'}
    if (((Get-ChildItem -LiteralPath $install -Force -Name | Sort-Object) -join '|') -cne 'D4Helper.exe|desk.json') {throw 'Unexpected runtime files'}
    Write-Output "Standalone EXE, starter examples, in-place upgrade and dry run passed. Report: $check"
} finally { $env:D4HELPER_DIAGNOSTIC=$oldDiagnostic }
