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
    $stage=Join-Path $PSScriptRoot ('target\portable\'+[guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $stage,$dest -Force | Out-Null
    if ((Get-Item -LiteralPath $dest).LinkType -or (Get-Item -LiteralPath (Split-Path $dest)).LinkType) {throw 'Unexpected linked release path'}
    $binary=Join-Path $dest 'D4Helper.exe'
    $config=Join-Path $dest 'desk.json'
    $archive=Join-Path $dest 'D4Helper.zip'
    $stagedBinary=Join-Path $stage 'D4Helper.exe'
    Copy-Item -LiteralPath (Join-Path $metadata.target_directory 'release\D4Helper.exe') -Destination $stagedBinary
    Set-Content -LiteralPath (Join-Path $stage 'VERSION') -Value $version -Encoding ascii -NoNewline
    $fresh=Start-Process -FilePath $stagedBinary -ArgumentList '--default' -WindowStyle Hidden -Wait -PassThru
    if ($fresh.ExitCode -ne 0) {throw 'Default generation failed'}
    if ((Test-Path -LiteralPath $binary) -and (Get-FileHash -LiteralPath $binary).Hash -ne (Get-FileHash -LiteralPath $stagedBinary).Hash) {
        $busy=@(Get-Process -Name D4Helper -ErrorAction SilentlyContinue | Where-Object Path -eq $binary)
        if ($busy.Count) {
            $close=Start-Process -FilePath $binary -ArgumentList '--quit-for-update' -WindowStyle Hidden -PassThru
            if (!$close.WaitForExit(5000) -or $close.ExitCode -ne 0) {throw 'Unable to request shutdown'}
            foreach($p in $busy){ if(!$p.WaitForExit(5000)){throw 'Program still in use. Exit from the tray.'} }
        }
    }
    if (!(Test-Path -LiteralPath $binary) -or (Get-FileHash -LiteralPath $binary).Hash -ne (Get-FileHash -LiteralPath $stagedBinary).Hash){Copy-Item -LiteralPath $stagedBinary -Destination $binary -Force}
    Copy-Item -LiteralPath (Join-Path $stage 'VERSION') -Destination $dest -Force
    if (!(Test-Path -LiteralPath $config)) {Copy-Item -LiteralPath (Join-Path $stage 'desk.json') -Destination $config}
    Compress-Archive -LiteralPath @($stagedBinary,(Join-Path $stage 'VERSION'),(Join-Path $stage 'desk.json')) -DestinationPath $archive -Force -CompressionLevel Optimal
    & ./tools/smoke.ps1 -Binary $binary -SkipDesktop:$SkipDesktop
    Write-Output "Release $version ready: $dest"
} finally { Pop-Location }
