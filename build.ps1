param([switch]$SkipDesktop)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $version=(Get-Content -LiteralPath VERSION -Raw).Trim()
    $metadata=cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or $metadata.packages[0].version -ne $version) { throw 'VERSION and Cargo.toml differ' }
    cargo fmt --check
    if ($LASTEXITCODE) { throw 'Formatting checks failed' }
    cargo clippy --release --locked --all-targets -- -D warnings
    if ($LASTEXITCODE) { throw 'Clippy failed' }
    cargo test --release --locked
    if ($LASTEXITCODE) { throw 'Tests failed' }
    cargo build --release --locked
    if ($LASTEXITCODE) { throw 'Build failed' }
    $dest=Join-Path $PSScriptRoot 'dist\rust'
    New-Item -ItemType Directory -Path $dest -Force | Out-Null
    if ((Get-Item -LiteralPath $dest).LinkType -or (Get-Item -LiteralPath (Split-Path $dest)).LinkType) {throw 'Unexpected linked release path'}
    $binary=Join-Path $dest 'D4Helper.exe'
    $built=Join-Path $metadata.target_directory 'release\D4Helper.exe'
    if ((Get-Item -LiteralPath $built).VersionInfo.ProductVersion -cne $version) {throw 'EXE version does not match VERSION'}
    $exists=Test-Path -LiteralPath $binary
    if ($exists -and (Get-Item -LiteralPath $binary).LinkType) {throw 'Unexpected linked executable'}
    if (!$exists -or (Get-FileHash -LiteralPath $binary).Hash -ne (Get-FileHash -LiteralPath $built).Hash) {
        $busy=@(Get-Process -Name D4Helper -ErrorAction SilentlyContinue | Where-Object Path -eq $binary)
        if ($busy.Count) {
            $close=Start-Process -FilePath $binary -ArgumentList '--quit-for-update' -WindowStyle Hidden -PassThru
            if (!$close.WaitForExit(5000) -or $close.ExitCode -ne 0) {throw 'Unable to request shutdown'}
            foreach($p in $busy){ if(!$p.WaitForExit(5000)){throw 'Program still in use. Exit from the tray.'} }
        }
        Copy-Item -LiteralPath $built -Destination $binary -Force
    }
    & ./tools/smoke.ps1 -Binary $binary -SkipDesktop:$SkipDesktop
    Write-Output "Release $version ready: $binary"
} finally { Pop-Location }
