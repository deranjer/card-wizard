param([Parameter(Mandatory)][string]$Destination)
$ErrorActionPreference = 'Stop'
$dest = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
if ((Test-Path -LiteralPath $dest) -or (Test-Path -LiteralPath "$dest.zip")) { throw 'Choose a new package destination' }
Push-Location $PSScriptRoot
try {
    $env:STUDIO_PROOFS = Join-Path $PSScriptRoot ("target/proof-" + [guid]::NewGuid())
    cargo build --locked --offline --release
    if ($LASTEXITCODE) { throw 'Release build failed' }
    cargo test --locked --offline --release produce_proofs -- --ignored
    if ($LASTEXITCODE) { throw 'Example generation failed' }
    $metadata = cargo metadata --locked --offline --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Could not locate dependency notices' }
    New-Item -ItemType Directory -Path $dest | Out-Null
    Copy-Item target/release/card-wizard-mcp.exe $dest
    Copy-Item target/release/card-wizard-studio.exe (Join-Path $dest CardWizardStudio.exe)
    Copy-Item README.md, ../LICENSE, "$env:STUDIO_PROOFS/Wayfarers.cwstudio", "$env:STUDIO_PROOFS/Wayfarers.xlsx", "$env:STUDIO_PROOFS/Calibration-A4.pdf", "$env:STUDIO_PROOFS/Calibration-Letter.pdf" -Destination $dest
    $notices = Join-Path $dest Notices
    New-Item -ItemType Directory -Path $notices | Out-Null
    foreach ($pkg in $metadata.packages) {
        $src = Split-Path $pkg.manifest_path
        if ($pkg.name -eq 'epaint_default_fonts') {
            Copy-Item "$src/fonts/*.txt" $notices
        }
        Get-ChildItem -LiteralPath $src -File | Where-Object Name -Match '^(LICENSE|LICENCE|COPYING|NOTICE)' | ForEach-Object {
            Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $notices "$($pkg.name)-$($pkg.version)-$($_.Name)")
        }
    }
    $metadata.packages | Select-Object name, version, license, repository | Export-Csv (Join-Path $notices Packages.csv) -NoTypeInformation
    Compress-Archive -Path "$dest/*" -DestinationPath "$dest.zip"
} finally {
    Remove-Item Env:STUDIO_PROOFS -ErrorAction SilentlyContinue
    Pop-Location
}

