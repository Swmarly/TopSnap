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
Invoke-Checked cargo build --release --locked --features installed --target-dir target/installed
Copy-Item target/release/topsnap.exe $portable.FullName
Copy-Item target/installed/release/topsnap.exe $installed.FullName
foreach ($directory in $portable,$installed) {
    Copy-Item LICENSE,README.md $directory.FullName
}
Invoke-Checked $vpk pack --packId TopSnap --packVersion $version --packTitle TopSnap `
    --packAuthors Swmarly --packDir $installed.FullName --mainExe topsnap.exe `
    --runtime win-x64 --channel win --instLocation PerUser --noPortable --delta None --outputDir $feed.FullName
$index = Get-Content "$feed/releases.win.json" -Raw | ConvertFrom-Json
$package = "TopSnap-$version-full.nupkg"
if ($index.Assets.Count -ne 1 -or $index.Assets[0].FileName -cne $package -or
    (Get-FileHash "$feed/$package").Hash -ne $index.Assets[0].SHA256) { throw 'Invalid update package' }
$env:TOPSNAP_TEST_FEED = $feed.FullName
Invoke-Checked cargo test --locked --features installed --target-dir target/installed local_release '--' --ignored

$zip = 'TopSnap-Portable-x64.zip'
$setup = 'TopSnap-Setup-x64.exe'
Compress-Archive -Path "$portable/*" -DestinationPath "$output/$zip" -Force
Copy-Item "$feed/TopSnap-win-Setup.exe" "$output/$setup"
Copy-Item "$feed/releases.win.json","$feed/$package" $output.FullName
@($zip,$setup,'releases.win.json',$package) | ForEach-Object {
    "$((Get-FileHash "$output/$_").Hash)  $_"
} | Set-Content "$output/SHA256SUMS.txt" -Encoding ASCII
Get-ChildItem $output.FullName
if ($env:GITHUB_OUTPUT) {
    "dist=target/dist/$version" >> $env:GITHUB_OUTPUT
    "version=$version" >> $env:GITHUB_OUTPUT
}
