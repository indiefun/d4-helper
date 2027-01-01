param([string]$Tag = $(if ($env:GITHUB_REF_TYPE -eq 'tag') { $env:GITHUB_REF_NAME }))
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$version = (Get-Content -LiteralPath (Join-Path $root 'VERSION') -Raw).Trim()
if ($version -cnotmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') { throw 'Invalid VERSION' }
if ($Tag -and $Tag -cne "v$version") { throw "Tag $Tag must match v$version" }
$manifest = Join-Path $root 'Cargo.toml'
$meta = cargo metadata --locked --no-deps --format-version 1 --manifest-path $manifest | ConvertFrom-Json
if ($LASTEXITCODE -or $meta.packages[0].version -cne $version) { throw 'Cargo.toml and VERSION differ' }
$notes = Get-Content -LiteralPath (Join-Path $root 'RELEASE_NOTES.md') -Encoding utf8 -Raw
if (!$notes.StartsWith("## D4 Helper v$version ") -or !$notes.Contains('D4Helper.zip')) { throw 'Update RELEASE_NOTES.md' }
$site = Join-Path $root 'site'
$index = Get-Content -LiteralPath (Join-Path $site 'index.html') -Encoding utf8 -Raw
$repo = 'https://github.com/indiefun/d4-helper/releases'
$download = "$repo/download/v$version/D4Helper.zip"
$links = @([regex]::Matches($index,'(?:href|src)="([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
$upgrade = "$repo/download/v$version/D4Helper.exe"
foreach ($required in $download,$upgrade,"https://gh-proxy.com/$download","$repo/tag/v$version") {
    if ($links -cnotcontains $required) { throw "Missing release link $required" }
}
if (!$index.Contains("<span>v$version</span>")) { throw 'Update the displayed website version' }
foreach ($link in $links) {
    if ($link.StartsWith('#')) {
        if (!$index.Contains('id="' + $link.Substring(1) + '"')) { throw "Missing anchor $link" }
    } elseif ($link.StartsWith('https://')) {
        if ($link.Contains("$repo/") -and $link -cnotin @($download,$upgrade,"https://gh-proxy.com/$download","$repo/tag/v$version")) { throw "Unexpected release URL $link" }
    } elseif (!(Test-Path -LiteralPath (Join-Path $site $link) -PathType Leaf)) { throw "Missing site asset $link" }
}
$worker = Get-Content -LiteralPath (Join-Path $root 'wrangler.jsonc') -Raw | ConvertFrom-Json
if ($worker.assets.directory -cne './site') { throw 'Only site/ may be deployed' }
Write-Output "Verified v$version release notes, website and download URLs."
