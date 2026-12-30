# SPDX-License-Identifier: GPL-3.0-only
#Requires -Version 7.2
param([switch]$Installer)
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
if ($Installer) {
    if ($IsWindows) {
        $setup = "$name-setup.exe"
        $compiler = Join-Path ${env:ProgramFiles(x86)} 'NSIS/makensis.exe'
        & $compiler '/V2' "/DVERSION=$($package.version)" "/DSTAGE=$stage" "/DOUTPUT=$temp\$setup" "$PSScriptRoot/setup.nsi"
        if ($LASTEXITCODE) { throw 'NSIS build failed.' }
        if ($env:GITHUB_ACTIONS -eq 'true') {
            $installed = Join-Path $env:LOCALAPPDATA 'Programs/Hackintosh Installer'
            if (Test-Path $installed) { throw 'Refusing to replace an existing installation.' }
            $proc = Start-Process -FilePath "$temp/$setup" -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
            if ($proc.ExitCode) { throw 'Setup failed.' }
            if ((Get-FileHash "$installed/$binary").Hash -ne (Get-FileHash "$stage/$binary").Hash) { throw 'Installed executable mismatch.' }
            $proc = Start-Process -FilePath "$installed/uninstall.exe" -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
            if ($proc.ExitCode -or (Test-Path "$installed/$binary")) { throw 'Uninstall failed.' }
        }
    } else {
        $setup = "$name.deb"
        $deb = Join-Path $temp 'deb'
        $doc = "$deb/usr/share/doc/hackintosh-installer"
        $icons = "$deb/usr/share/icons/hicolor/256x256/apps"
        New-Item -ItemType Directory -Force -Path "$deb/DEBIAN","$deb/usr/bin","$deb/usr/share/applications",$doc,$icons | Out-Null
        Copy-Item "$stage/$binary" "$deb/usr/bin/"
        Copy-Item "$stage/hackintosh-installer.desktop" "$deb/usr/share/applications/"
        Copy-Item "$stage/logo.png" "$icons/hackintosh-installer.png"
        Copy-Item "$stage/LICENSE" "$doc/copyright"
        Copy-Item "$stage/*.txt" $doc
        @(
            'Package: hackintosh-installer'
            "Version: $($package.version)"
            'Architecture: amd64'
            'Maintainer: Hackintosh Installer <berksemerci@users.noreply.github.com>'
            'Depends: libc6, libgcc-s1, libgl1, libx11-6, libxkbcommon0, curl, util-linux'
            'Description: Hardware compatibility and OpenCore EFI preparation assistant'
        ) | Set-Content "$deb/DEBIAN/control" -Encoding ascii
        dpkg-deb --root-owner-group --build $deb "$temp/$setup"
        if ($LASTEXITCODE) { throw 'Debian build failed.' }
        dpkg-deb --extract "$temp/$setup" "$check/deb"
        if ($LASTEXITCODE -or (Get-FileHash "$check/deb/usr/bin/$binary").Hash -ne (Get-FileHash "$stage/$binary").Hash) { throw 'Debian binary check failed.' }
        & "$check/deb/usr/bin/$binary" --lang en scan | Out-Null
        if ($LASTEXITCODE) { throw 'Debian package scan failed.' }
    }
    $sum = (Get-FileHash "$temp/$setup").Hash.ToLowerInvariant()
    Move-Item -LiteralPath "$temp/$setup" -Destination "$output/$setup" -Force
    "$sum  $setup" | Set-Content "$output/$setup.sha256" -Encoding ascii
}
$scratch = Get-Item -LiteralPath $temp
if ($scratch.Parent.FullName -eq $manifest.target_directory -and $scratch.Name -match '^bundle-[0-9a-f-]{36}$') {
    Remove-Item -LiteralPath $scratch.FullName -Recurse -Force
}
