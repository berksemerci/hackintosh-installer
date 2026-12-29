# SPDX-License-Identifier: GPL-3.0-only
# Exercise Storage orchestration without importing the Storage module or touching disks.
$ErrorActionPreference = 'Stop'
$PSModuleAutoLoadingPreference = 'None'
$script:steps = ''
$script:dev = @{
    Number=8; Path='mock-device'; FriendlyName='Mock'; SerialNumber='test-001'
    BusType='USB'; Size=64GB; LogicalSectorSize=512; HealthStatus='Healthy'
    NumberOfPartitions=1; PartitionStyle='GPT'; IsBoot=$false
}
function Get-MockDisk($Path) { $script:dev }
function Get-MockPartition($DriveLetter,$DiskNumber) {
    if ($DriveLetter -eq 'C') { return @{DiskNumber=0} }
    @{DiskNumber=8; AccessPaths=@('X:\')}
}
function Clear-MockDisk($InputObject,[switch]$RemoveData,[switch]$RemoveOEM,[switch]$Confirm) {
    if ($InputObject.Number -ne 8 -or !$RemoveData -or !$RemoveOEM) { throw 'clear' }
    $script:steps += 'clear '
}
function Initialize-MockDisk($Path,$PartitionStyle) {
    if ($Path -ne 'mock-device' -or $PartitionStyle -ne 'MBR') { throw 'init' }
    $script:steps += 'MBR '
}
function New-MockPartition($DiskPath,$Size,[switch]$IsActive,[switch]$AssignDriveLetter) {
    if ($Size -ne 30GB -or !$IsActive -or !$AssignDriveLetter -or $DiskPath -ne 'mock-device') { throw 'partition' }
    $script:steps += 'active '
    @{DiskNumber=8}
}
function Format-MockVolume($Partition,$FileSystem,$NewFileSystemLabel,[switch]$Confirm) {
    if ($Partition.DiskNumber -ne 8 -or $FileSystem -ne 'FAT32' -or $NewFileSystemLabel -ne 'OPENCORE') { throw 'format' }
    $script:steps += 'FAT32'
    @{FileSystem='FAT32';DriveLetter='X'}
}
$source = [IO.File]::ReadAllText("$PSScriptRoot/../src/media/windows.ps1")
$source = $source -replace '(?m)^if \(!\(\[Security\..+$','if ($false) {'
$source = $source -replace '-(Disk|Partition|Volume)\b','-Mock$1'
$source = $source.Replace('-MockPartition $p','-Partition $p')
$code = [scriptblock]::Create($source)
$env:HI_ACTION='prepare'
$env:HI_ID='8'
$env:HI_PATH='mock-device'
$env:HI_MODEL='Mock'
$env:HI_SIZE=[string](64GB)
$env:HI_SERIAL='test-001'
$env:HI_PROTECT='C'
function Assert-Rejected {
    try { & $code } catch {
        if ($script:steps -or $_.Exception.Message -notin @('USB identity changed','Source disk protected')) { throw }
        return
    }
    throw 'Accepted unsafe target'
}
$dev.IsBoot=$true
Assert-Rejected
$dev.IsBoot=$false
$dev.SerialNumber='replacement'
Assert-Rejected
$dev.SerialNumber='test-001'
$env:HI_PROTECT='X'
Assert-Rejected
$env:HI_PROTECT='C'
$result = & $code
if ($result -ne 'X:\' -or $steps -ne 'clear MBR active FAT32') { throw "Unexpected: $steps" }
