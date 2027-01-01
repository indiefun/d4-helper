param([switch]$DryRun,[switch]$Tray)
$ErrorActionPreference='Stop'
$exe=Join-Path $PSScriptRoot 'dist\rust\D4Helper.exe'
if (!(Test-Path -LiteralPath $exe)) {& (Join-Path $PSScriptRoot 'build.ps1')}
$params=@()
if ($DryRun){$params+='--dry-run'}
if ($Tray){$params+='--tray'}
& $exe @params
