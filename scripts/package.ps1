param([string]$Tag = '')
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

$channel = 'win-machine'

$work = Join-Path 'target' ([guid]::NewGuid().ToString('N'))
$portable = New-Item -ItemType Directory -Path "$work/portable" -Force
$installed = New-Item -ItemType Directory -Path "$work/installed"
$feed = New-Item -ItemType Directory -Path "$work/feed"
$output = New-Item -ItemType Directory -Path "target/dist/$version" -Force
$vpk = 'target/tools/vpk.exe'
if (!(Test-Path $vpk)) {
    Invoke-Checked dotnet tool install vpk --tool-path target/tools --version 1.2.161
}
if (!(dotnet tool list --tool-path target/tools | Select-String '^vpk\s+1\.2\.161\s')) { throw 'Expected vpk 1.2.161 in target/tools' }

Invoke-Checked cargo test --locked --no-default-features
Invoke-Checked cargo build --release --locked --no-default-features
Invoke-Checked cargo test --locked --features installed --target-dir target/installed
Invoke-Checked cargo build --release --locked --features machine-install --target-dir target/installed
Copy-Item target/release/topsnap.exe $portable.FullName
Copy-Item target/installed/release/topsnap.exe $installed.FullName
foreach ($directory in $portable,$installed) {
    Copy-Item LICENSE,README.md $directory.FullName
}
Invoke-Checked $vpk pack --packId TopSnap --packVersion $version --packTitle TopSnap `
    --packAuthors Swmarly --packDir $installed.FullName --mainExe topsnap.exe `
    --runtime win-x64 --channel $channel --instLocation PerMachine --noPortable --delta None --outputDir $feed.FullName
$index = Get-Content "$feed/releases.$channel.json" -Raw | ConvertFrom-Json
$package = "TopSnap-$version-$channel-full.nupkg"
if ($index.Assets.Count -ne 1 -or $index.Assets[0].FileName -cne $package -or
    (Get-FileHash "$feed/$package").Hash -ne $index.Assets[0].SHA256) { throw 'Invalid update package' }
$env:TOPSNAP_TEST_FEED = $feed.FullName
$env:TOPSNAP_TEST_CHANNEL = $channel
Invoke-Checked cargo test --locked --features installed --target-dir target/installed local_release '--' --ignored

$env:TOPSNAP_INNER_SETUP = Join-Path $feed.FullName "TopSnap-$channel-Setup.exe"
try {
    Invoke-Checked cargo build --release --locked --features setup-wrapper --bin topsnap-setup --target-dir target/setup
} finally {
    Remove-Item Env:TOPSNAP_INNER_SETUP
}
$machineSetup = 'target/setup/release/topsnap-setup.exe'
$migration = New-Item -ItemType Directory -Path "$work/migration"
$migrationFeed = New-Item -ItemType Directory -Path "$work/migration-feed"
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

$zip = 'TopSnap-Portable-x64.zip'
$setup = 'TopSnap-Setup-x64.exe'
Compress-Archive -Path "$portable/*" -DestinationPath "$output/$zip" -Force
Copy-Item $machineSetup "$output/$setup"
Copy-Item "$feed/releases.$channel.json","$feed/$package" $output.FullName
$legacyPackage = "TopSnap-$version-full.nupkg"
Copy-Item "$migrationFeed/releases.win.json","$migrationFeed/$legacyPackage" $output.FullName
$artifacts = @($zip,$setup,"releases.$channel.json",$package,'releases.win.json',$legacyPackage)
$artifacts | ForEach-Object {
    "$((Get-FileHash "$output/$_").Hash)  $_"
} | Set-Content "$output/SHA256SUMS.txt" -Encoding ASCII
Get-ChildItem $output.FullName
if ($env:GITHUB_OUTPUT) {
    "dist=target/dist/$version" >> $env:GITHUB_OUTPUT
    "version=$version" >> $env:GITHUB_OUTPUT
}
