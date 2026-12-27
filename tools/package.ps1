$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Set-Location (Split-Path $PSScriptRoot -Parent)

function Invoke-Cargo {
    $output = & cargo @args
    if ($LASTEXITCODE -ne 0) { throw "cargo $($args[0]) failed" }
    $output
}

function Get-CrateLicenses($metadata, $target) {
    'Rust standard library'
    'License: MIT OR Apache-2.0, used under Apache-2.0, see Apache-2.0.txt'
    'Source: https://github.com/rust-lang/rust'
    ''
    $crates = @{}
    foreach ($package in $metadata.packages) { $crates["$($package.name) v$($package.version)"] = $package }
    $names = Invoke-Cargo tree --locked -p brown-noise --edges normal --target $target --prefix none --format '{p}' |
        ForEach-Object { ($_ -split ' ')[0..1] -join ' ' } | Sort-Object -Unique
    foreach ($name in $names) {
        $package = $crates[$name]
        if (-not $package) { throw "cargo metadata doesn't know $name" }
        if (-not $package.source) { continue }
        '=' * 80
        $name
        "License: $($package.license)"
        if ($package.repository) { "Source: $($package.repository)" }
        $texts = Get-ChildItem (Split-Path $package.manifest_path -Parent) -Recurse -Depth 2 -File |
            Where-Object { $_.Name -match '^(wordmark-)?(LICEN[SC]E|COPYING|NOTICE|OFL|UFL|UNLICENSE)' -and $_.Extension -notin '.rs', '.html' }
        if (-not $texts) {
            if ($package.license -match 'Apache-2\.0') { 'Used under Apache-2.0, see Apache-2.0.txt' }
            elseif ($package.license -ne 'WTFPL') { throw "$name comes without its license text" }
        }
        foreach ($text in $texts) {
            ''
            [IO.File]::ReadAllText($text.FullName).Trim()
        }
        ''
    }
}

$target = if ($IsLinux) { 'x86_64-unknown-linux-gnu' } else { 'x86_64-pc-windows-msvc' }
$metadata = Invoke-Cargo metadata --locked --format-version 1 --filter-platform $target | ConvertFrom-Json
$version = ($metadata.packages | Where-Object { $_.name -eq 'brown-noise' -and -not $_.source }).version
Invoke-Cargo build --locked --release -p brown-noise

$output = 'target/package'
if (Test-Path $output) { Remove-Item $output -Recurse -Force }
$name = if ($IsLinux) { "brown-noise-$version-linux" } else { "brown-noise-$version-portable" }
$folder = "$output/$name"
New-Item -ItemType Directory "$folder/licenses" | Out-Null
Copy-Item ($IsLinux ? 'target/release/brown-noise' : 'target/release/brown-noise.exe') $folder
Copy-Item 'LICENSE' "$folder/LICENSE.txt"
Copy-Item 'brown-noise/README.md' "$folder/README.txt"
Copy-Item 'tools/licenses/Apache-2.0.txt' "$folder/licenses"
[IO.File]::WriteAllLines("$PWD/$folder/licenses/Rust-crates.txt", [string[]](Get-CrateLicenses $metadata $target))

if ($IsLinux) {
    tar --create --gzip --file "$output/$name.tar.gz" --directory $output $name
    if ($LASTEXITCODE -ne 0) { throw 'tar failed' }
} else {
    $compiler = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
    if (-not (Test-Path $compiler)) { throw 'The installer needs Inno Setup 6, from https://jrsoftware.org/isinfo.php' }
    & $compiler /Qp "/DVersion=$version" "/DSource=$PWD\target\package\$name" 'tools\installer\brown-noise.iss'
    if ($LASTEXITCODE -ne 0) { throw 'Inno Setup failed' }
    Copy-Item 'tools/portable.txt' $folder
    Compress-Archive $folder "$output/$name.zip"
}
Get-ChildItem $output -File | ForEach-Object { "Packed $($_.Name), $([math]::Round($_.Length / 1MB, 1)) MB" }
