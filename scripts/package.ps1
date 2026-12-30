# SPDX-License-Identifier: GPL-3.0-only
#Requires -Version 7.2
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Set-Location (Split-Path -Parent $PSScriptRoot)
if ((!$IsWindows -and !$IsLinux) -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') {
    throw 'Use a native Windows or Linux x86-64 host.'
}

$manifest = cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Cannot read Cargo metadata.' }
$package = $manifest.packages | Where-Object name -EQ 'hackintosh-installer'
$platform = if ($IsWindows) { 'windows' } else { 'linux' }
$name = "$($package.name)-$($package.version)-$platform-x86_64"
$binary = if ($IsWindows) { 'hackintosh-installer.exe' } else { 'hackintosh-installer' }
$output = Join-Path $manifest.target_directory 'dist'
$temp = Join-Path $manifest.target_directory ("bundle-" + [guid]::NewGuid())
$stage = Join-Path $temp $name
$check = Join-Path $temp 'check'
New-Item -ItemType Directory -Path $output, $stage, $check -Force | Out-Null

cargo build --release --locked
if ($LASTEXITCODE) { throw 'Release build failed.' }
Copy-Item -LiteralPath (Join-Path $manifest.target_directory "release/$binary") -Destination $stage
Copy-Item -LiteralPath 'LICENSE', 'docs/START-HERE.txt' -Destination $stage
Copy-Item -LiteralPath 'assets/fonts/LICENSE.txt' -Destination "$stage/Inter-LICENSE.txt"
if ($IsWindows) {
    $file = "$name.zip"
    $path = Join-Path $temp $file
    [IO.Compression.ZipFile]::CreateFromDirectory($stage, $path, 'Optimal', $true)
    [IO.Compression.ZipFile]::ExtractToDirectory($path, $check)
} else {
    Copy-Item -LiteralPath 'assets/logo.png', 'assets/hackintosh-installer.desktop' -Destination $stage
    $file = "$name.tar.gz"
    $path = Join-Path $temp $file
    tar -czf $path -C $temp $name
    if ($LASTEXITCODE) { throw 'Cannot create tar archive.' }
    tar -xzf $path -C $check
    if ($LASTEXITCODE) { throw 'Cannot unpack tar archive.' }
}

$unpacked = Join-Path $check $name
foreach ($item in Get-ChildItem -LiteralPath $stage -File) {
    $actual = Get-FileHash -LiteralPath (Join-Path $unpacked $item.Name)
    if ($actual.Hash -ne (Get-FileHash -LiteralPath $item.FullName).Hash) {
        throw "Archive verification failed for $($item.Name)"
    }
}
# Run from outside the source tree's working directory. Never ship hardware reports.
Push-Location $unpacked
try {
    $scan = & (Join-Path $unpacked $binary) scan | Out-String
    if ($LASTEXITCODE -or !($scan | ConvertFrom-Json).hardware) {
        throw 'The extracted program could not produce a hardware report.'
    }
} finally {
    Pop-Location
}
$hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
Move-Item -LiteralPath $path -Destination (Join-Path $output $file) -Force
"$hash  $file" | Set-Content -LiteralPath (Join-Path $output "$file.sha256") -Encoding ascii
Write-Output "$file  SHA-256 $hash"
$scratch = Get-Item -LiteralPath $temp
if ($scratch.Parent.FullName -eq $manifest.target_directory -and $scratch.Name -match '^bundle-[0-9a-f-]{36}$') {
    Remove-Item -LiteralPath $scratch.FullName -Recurse -Force
}
