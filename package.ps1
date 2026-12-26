param([Parameter(Mandatory)][string]$Destination)
$ErrorActionPreference = 'Stop'
$dest = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
$hostTriple = ((rustc -vV | Select-String '^host: ').Line -split ' ')[1]
$archive = if ($IsLinux) { "$dest.tar.gz" } else { "$dest.zip" }
if ((Test-Path -LiteralPath $dest) -or (Test-Path -LiteralPath $archive)) { throw 'Choose a new package destination' }
Push-Location $PSScriptRoot
try {
    $env:STUDIO_PROOFS = Join-Path $PSScriptRoot ("target/proof-" + [guid]::NewGuid())
    cargo build --locked --offline --release
    if ($LASTEXITCODE) { throw 'Release build failed' }
    cargo test --locked --offline --release produce_proofs -- --ignored
    if ($LASTEXITCODE) { throw 'Example generation failed' }
    $metadata = cargo metadata --locked --offline --format-version 1 --filter-platform $hostTriple | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Could not locate dependency notices' }
    New-Item -ItemType Directory -Path $dest | Out-Null
    if ($IsLinux -or $IsMacOS) {
        Copy-Item target/release/card-wizard-mcp $dest
        if ($IsMacOS) {
            $app = Join-Path $dest 'Card Wizard Studio.app'
            $contents = Join-Path $app 'Contents'
            $bin = New-Item -ItemType Directory -Path (Join-Path $contents 'MacOS') -Force
            $version = ($metadata.packages | Where-Object name -eq 'card-wizard-studio').version
            $plist = @"
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Card Wizard Studio</string>
<key>CFBundleIdentifier</key><string>com.deranjer.cardwizard.studio</string>
<key>CFBundleExecutable</key><string>CardWizardStudio</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
"@
            Set-Content -LiteralPath (Join-Path $contents 'Info.plist') -Value $plist -Encoding utf8NoBOM
            Copy-Item target/release/card-wizard-studio (Join-Path $bin.FullName CardWizardStudio)
            codesign --force --sign - $app
            if ($LASTEXITCODE) { throw 'Ad hoc signing failed' }
        } else {
            Copy-Item target/release/card-wizard-studio $dest
        }
    } else {
        Copy-Item target/release/card-wizard-mcp.exe $dest
        Copy-Item target/release/card-wizard-studio.exe (Join-Path $dest CardWizardStudio.exe)
    }
    Copy-Item docs/studio.md (Join-Path $dest README.md)
    Copy-Item LICENSE, "$env:STUDIO_PROOFS/Wayfarers.cwstudio", "$env:STUDIO_PROOFS/Wayfarers.xlsx", "$env:STUDIO_PROOFS/Calibration-A4.pdf", "$env:STUDIO_PROOFS/Calibration-Letter.pdf" -Destination $dest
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
    if ($IsLinux) {
        tar -czf $archive -C $dest .
        if ($LASTEXITCODE) { throw 'Packaging failed' }
    } elseif ($IsMacOS) {
        ditto -c -k --sequesterRsrc $dest $archive
        if ($LASTEXITCODE) { throw 'Packaging failed' }
    } else {
        Compress-Archive -Path "$dest/*" -DestinationPath $archive
    }
} finally {
    Remove-Item Env:STUDIO_PROOFS -ErrorAction SilentlyContinue
    Pop-Location
}
