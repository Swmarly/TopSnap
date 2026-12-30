param([string]$Tag = '', [string]$UiAccessSigningThumbprint = '')
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

function Invoke-Checked {
    param([string]$Tool, [Parameter(ValueFromRemainingArguments)] [string[]]$Arguments)
    & $Tool @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Tool failed: $LASTEXITCODE" }
}

$metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'Cannot read Cargo metadata' }
$version = $metadata.packages[0].version
if ($version -notmatch '^\d+\.\d+\.\d+$' -or ($Tag -and $Tag -cne "v$version")) {
    throw "Expected stable release tag v$version, received '$Tag'."
}
if ($env:GITHUB_ACTIONS -and "https://github.com/$env:GITHUB_REPOSITORY" -ne $metadata.packages[0].repository) {
    throw 'Set package.repository to your public update repository before building a fork.'
}

$channel = 'win'
$location = 'PerUser'
$features = 'installed'
$signOptions = @()
$distribution = $version
if ($UiAccessSigningThumbprint) {
    if ($UiAccessSigningThumbprint -notmatch '^[a-fA-F0-9]{40}$') {
        throw 'Use the 40-character thumbprint of a trusted Authenticode certificate.'
    }
    $channel = 'win-uiaccess'
    $location = 'PerMachine'
    $features = 'ui-access'
    $distribution = "$version-uiaccess"
    $signOptions = @('--signParams', "/sha1 $UiAccessSigningThumbprint /fd SHA256 /tr http://timestamp.digicert.com /td SHA256")
}

$work = Join-Path 'target' ([guid]::NewGuid().ToString('N'))
$portable = New-Item -ItemType Directory -Path "$work/portable" -Force
$installed = New-Item -ItemType Directory -Path "$work/installed"
$feed = New-Item -ItemType Directory -Path "$work/feed"
$output = New-Item -ItemType Directory -Path "target/dist/$distribution" -Force
$vpk = 'target/tools/vpk.exe'
if (!(Test-Path $vpk)) {
    Invoke-Checked dotnet tool install vpk --tool-path target/tools --version 1.2.161
}
if (!(dotnet tool list --tool-path target/tools | Select-String '^vpk\s+1\.2\.161\s')) { throw 'Expected vpk 1.2.161 in target/tools' }

Invoke-Checked cargo test --locked --no-default-features
Invoke-Checked cargo build --release --locked --no-default-features
Invoke-Checked cargo test --locked --features installed --target-dir target/installed
Invoke-Checked cargo build --release --locked --features $features --target-dir target/installed
Copy-Item target/release/topsnap.exe $portable.FullName
Copy-Item target/installed/release/topsnap.exe $installed.FullName
foreach ($directory in $portable,$installed) {
    Copy-Item LICENSE,README.md $directory.FullName
}
Invoke-Checked $vpk pack --packId TopSnap --packVersion $version --packTitle TopSnap `
    --packAuthors Swmarly --packDir $installed.FullName --mainExe topsnap.exe `
    --runtime win-x64 --channel $channel --instLocation $location --noPortable --delta None --outputDir $feed.FullName @signOptions
$index = Get-Content "$feed/releases.$channel.json" -Raw | ConvertFrom-Json
$package = if ($UiAccessSigningThumbprint) {
    "TopSnap-$version-$channel-full.nupkg"
} else {
    "TopSnap-$version-full.nupkg"
}
if ($index.Assets.Count -ne 1 -or $index.Assets[0].FileName -cne $package -or
    (Get-FileHash "$feed/$package").Hash -ne $index.Assets[0].SHA256) { throw 'Invalid update package' }
if ($UiAccessSigningThumbprint) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead("$feed/$package")
    try {
        $executables = @($archive.Entries | Where-Object { $_.Name -ceq 'topsnap.exe' })
        if ($executables.Count -ne 1) { throw 'Expected one TopSnap executable in the update package.' }
        $signedExe = Join-Path $work 'signed-topsnap.exe'
        [IO.Compression.ZipFileExtensions]::ExtractToFile($executables[0], $signedExe)
        $signature = Get-AuthenticodeSignature $signedExe
        if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Thumbprint -ne $UiAccessSigningThumbprint) {
            throw 'The packaged TopSnap executable must carry the specified trusted signature.'
        }
    } finally {
        $archive.Dispose()
    }
}
$env:TOPSNAP_TEST_FEED = $feed.FullName
$env:TOPSNAP_TEST_CHANNEL = $channel
Invoke-Checked cargo test --locked --features installed --target-dir target/installed local_release '--' --ignored

$migrationFeed = $null
if ($UiAccessSigningThumbprint) {
    $migration = New-Item -ItemType Directory -Path "$work/migration"
    $migrationFeed = New-Item -ItemType Directory -Path "$work/migration-feed"
    $machineSetup = "$feed/TopSnap-$channel-Setup.exe"
    $signature = Get-AuthenticodeSignature $machineSetup
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Thumbprint -ne $UiAccessSigningThumbprint) {
        throw 'The migration installer must carry the specified trusted signature.'
    }
    Copy-Item $machineSetup "$migration/TopSnap-Machine-Setup.exe"
    $env:TOPSNAP_MIGRATION_SETUP_SHA256 = (Get-FileHash $machineSetup).Hash
    try {
        Invoke-Checked cargo build --release --locked --features migrate-install --target-dir target/installed
    } finally {
        Remove-Item Env:TOPSNAP_MIGRATION_SETUP_SHA256
    }
    Copy-Item target/installed/release/topsnap.exe $migration.FullName
    Invoke-Checked $vpk pack --packId TopSnap --packVersion $version --packTitle TopSnap `
        --packAuthors Swmarly --packDir $migration.FullName --mainExe topsnap.exe `
        --runtime win-x64 --channel win --instLocation PerUser --noPortable --delta None --outputDir $migrationFeed.FullName
    $env:TOPSNAP_TEST_FEED = $migrationFeed.FullName
    $env:TOPSNAP_TEST_CHANNEL = 'win'
    Invoke-Checked cargo test --locked --features installed --target-dir target/installed local_release '--' --ignored
}

$zip = 'TopSnap-Portable-x64.zip'
$setup = 'TopSnap-Setup-x64.exe'
Compress-Archive -Path "$portable/*" -DestinationPath "$output/$zip" -Force
Copy-Item "$feed/TopSnap-$channel-Setup.exe" "$output/$setup"
Copy-Item "$feed/releases.$channel.json","$feed/$package" $output.FullName
$artifacts = @($zip,$setup,"releases.$channel.json",$package)
if ($migrationFeed) {
    $legacyFiles = @('releases.win.json', "TopSnap-$version-full.nupkg")
    foreach ($file in $legacyFiles) {
        Copy-Item "$migrationFeed/$file" $output.FullName
    }
    $artifacts += $legacyFiles
}
$artifacts | ForEach-Object {
    "$((Get-FileHash "$output/$_").Hash)  $_"
} | Set-Content "$output/SHA256SUMS.txt" -Encoding ASCII
Get-ChildItem $output.FullName
if ($env:GITHUB_OUTPUT) {
    "dist=target/dist/$distribution" >> $env:GITHUB_OUTPUT
    "version=$version" >> $env:GITHUB_OUTPUT
}
