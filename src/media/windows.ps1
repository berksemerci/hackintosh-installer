# SPDX-License-Identifier: GPL-3.0-only
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
function Get-Candidates {
    foreach ($d in Get-Disk) {
        if ($d.BusType -ne 'USB' -or $d.IsBoot -or $d.IsSystem -or $d.IsOffline -or
            $d.IsReadOnly -or $d.IsClustered -or $d.LogicalSectorSize -ne 512 -or
            !$d.Path -or !("$($d.SerialNumber)".Trim()) -or $d.HealthStatus -ne 'Healthy') { continue }
        $parts = @()
        if ($d.NumberOfPartitions) { $parts = @(Get-Partition -DiskNumber $d.Number) }
        if ($parts.Count -ne $d.NumberOfPartitions) { continue }
        $unsafe = $false
        foreach ($p in $parts) {
            if ($p.IsSystem -or $p.IsBoot -or $p.IsReadOnly) { $unsafe = $true }
            foreach ($path in $p.AccessPaths) {
                if ($path -and $path -notmatch '^[A-Z]:\\$|^\\\\\?\\Volume\{') { $unsafe = $true }
            }
        }
        if (!$unsafe) { $d }
    }
}
if ($env:HI_ACTION -eq 'list') {
    $list = @(foreach ($d in Get-Candidates) {
        @{ id="$($d.Number)"; serial="$($d.SerialNumber)"; model="$($d.FriendlyName)"; bytes=$d.Size; path=$d.Path }
    })
    ConvertTo-Json -InputObject $list -Compress
    exit
}
if ($env:HI_ACTION -ne 'prepare') { throw 'Invalid operation' }
if (!([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Administrator privileges required'
}
$disk = @(Get-Candidates | Where-Object {
    "$($_.Number)" -ceq $env:HI_ID -and $_.Path -ceq $env:HI_PATH -and
    "$($_.SerialNumber)" -ceq $env:HI_SERIAL -and "$($_.Size)" -ceq $env:HI_SIZE -and
    "$($_.FriendlyName)" -ceq $env:HI_MODEL
})
if ($disk.Count -ne 1) { throw 'USB identity changed' }
$d = $disk[0]
foreach ($letter in ($env:HI_PROTECT -split ',')) {
    $source = @(Get-Partition -DriveLetter $letter)
    if ($source.Count -ne 1 -or $source[0].DiskNumber -eq $d.Number) { throw 'Source disk protected' }
}
if ($d.PartitionStyle -ne 'RAW') {
    Clear-Disk -InputObject $d -RemoveData -RemoveOEM -Confirm:$false
}
Initialize-Disk -Path $d.Path -PartitionStyle MBR
$updated = Get-Disk -Path $d.Path
if ($updated.BusType -ne 'USB' -or $updated.SerialNumber -cne $d.SerialNumber -or $updated.Size -ne $d.Size) {
    throw 'USB changed after initialization'
}
$length = [Math]::Min([int64]30GB,[int64]($updated.Size - 8MB))
$p = New-Partition -DiskPath $updated.Path -Size $length -IsActive -AssignDriveLetter
$v = Format-Volume -Partition $p -FileSystem FAT32 -NewFileSystemLabel OPENCORE -Confirm:$false
if ($v.FileSystem -ne 'FAT32' -or !$v.DriveLetter) { throw 'FAT32 mount failed' }
"$($v.DriveLetter):\"
