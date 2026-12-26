# Only the explicitly authorized hosted ARM64 branch, never a user's machine.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows' -or $env:RUNNER_ARCH -ne 'ARM64' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:GITHUB_REPOSITORY -ne 'LylianMichel/DiskForge' -or $env:GITHUB_REF -ne 'refs/heads/test/dfu-008-vhd-cloud-isolated') {
    throw 'VHD83_NOT_RUN_WRONG_RUNNER'
}
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'VHD83_NOT_RUN_NO_ADMIN' }
$required = @('New-VHD','Get-VHD','Mount-DiskImage','Dismount-DiskImage','Get-DiskImage','Get-Disk','Initialize-Disk','New-Partition','Get-Partition','Get-Volume','Format-Volume')
foreach ($cmd in $required) { if (-not (Get-Command $cmd -ErrorAction SilentlyContinue)) { throw "VHD83_NOT_RUN_MISSING_$cmd" } }
$temp = [IO.Path]::GetFullPath($env:RUNNER_TEMP)
$ancestor = Get-Item -LiteralPath $temp
while ($null -ne $ancestor) {
    if ($ancestor -isnot [IO.DirectoryInfo] -or ($ancestor.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'VHD83_NOT_RUN_TEMP_REPARSE' }
    $ancestor = $ancestor.Parent
}
$hostDrive = [IO.DriveInfo]::new([IO.Path]::GetPathRoot($temp))
$root = Join-Path $temp ("dfu83-vhd-" + [guid]::NewGuid().ToString('N'))
if (Test-Path -LiteralPath $root) { throw 'VHD83_NOT_RUN_PREEXISTING_ROOT' }
New-Item -ItemType Directory -Path $root | Out-Null
$initial = @(Get-Disk | Sort-Object Number | ForEach-Object { "$($_.Number)|$($_.UniqueId)|$($_.Size)|$($_.IsSystem)|$($_.IsBoot)|$($_.PartitionStyle)" })
$initialNumbers = @(Get-Disk | ForEach-Object Number)
$owned = [Collections.Generic.List[object]]::new()
function Assert-Capacity {
    if ($hostDrive.AvailableFreeSpace -lt 2GB) { throw 'VHD83_NOT_RUN_HOST_LOW_SPACE' }
    $sum = 0L
    foreach ($item in $owned) {
        $file = Get-Item -LiteralPath $item.Path
        if ($file -isnot [IO.FileInfo] -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'VHD83_IMAGE_CHANGED' }
        $sum += $file.Length
    }
    if ($sum -gt 512MB) { throw 'VHD83_BACKING_LIMIT' }
}
function Image-FileId([string] $path) {
    $out = & "$env:SystemRoot\System32\fsutil.exe" file queryfileid $path 2>$null
    if ($LASTEXITCODE -ne 0) { throw 'VHD83_IMAGE_FILEID_UNAVAILABLE' }
    $matches = [regex]::Matches(($out -join ' '), '0x[0-9A-Fa-f]{16,32}')
    if ($matches.Count -ne 1) { throw 'VHD83_IMAGE_FILEID_AMBIGUOUS' }
    return $matches[0].Value.ToLowerInvariant()
}
function Attest([object] $item) {
    Assert-Capacity
    if ((Image-FileId $item.Path) -ne $item.FileId) { throw 'VHD83_IMAGE_FILEID_CHANGED' }
    $vhd = Get-VHD -Path $item.Path
    if ($vhd.VhdType -ne 'Dynamic' -or $vhd.Size -ne $item.Size -or $vhd.DiskIdentifier -ne $item.Identifier -or -not $vhd.Attached -or $vhd.Path -ne $item.Path) { throw 'VHD83_VHD_IDENTITY_REFUSED' }
    $image = Get-DiskImage -ImagePath $item.Path
    if (-not $image.Attached -or $image.ImagePath -ne $item.Path) { throw 'VHD83_IMAGE_NOT_ATTACHED' }
    $disks = @($image | Get-Disk)
    if ($disks.Count -ne 1) { throw 'VHD83_DISK_AMBIGUOUS' }
    $disk = $disks[0]
    if ($disk.Number -ne $vhd.DiskNumber -or $disk.Number -in $initialNumbers -or $disk.IsBoot -or $disk.IsSystem -or $disk.Size -ne $item.Size -or $disk.BusType -notin @('File Backed Virtual','Virtual') -or [string]::IsNullOrWhiteSpace($disk.UniqueId)) { throw 'VHD83_DISK_REFUSED' }
    if ($null -ne $item.DiskNumber -and ($disk.Number -ne $item.DiskNumber -or $disk.UniqueId -ne $item.DiskUnique)) { throw 'VHD83_DISK_CHANGED' }
    return $disk
}
function Make-Image([string] $name, [long] $size) {
    Assert-Capacity
    $path = Join-Path $root "$name.vhdx"
    if (Test-Path -LiteralPath $path) { throw 'VHD83_PREEXISTING_IMAGE' }
    New-VHD -Path $path -Dynamic -SizeBytes $size | Out-Null
    $vhd = Get-VHD -Path $path
    if ($vhd.VhdType -ne 'Dynamic' -or $vhd.Size -ne $size -or $vhd.Attached -or $vhd.Path -ne $path -or [string]::IsNullOrWhiteSpace([string]$vhd.DiskIdentifier)) { throw 'VHD83_NEW_IMAGE_REFUSED' }
    $item = [pscustomobject]@{ Path=$path; Size=$size; Identifier=$vhd.DiskIdentifier; FileId=(Image-FileId $path); DiskNumber=$null; DiskUnique=$null; Letter=$null; PartitionNumber=$null; VolumeUnique=$null }
    $owned.Add($item)
    Mount-DiskImage -ImagePath $path -Access ReadWrite -NoDriveLetter | Out-Null
    $disk = Attest $item
    if ($disk.PartitionStyle -ne 'RAW' -or @(Get-Partition -DiskNumber $disk.Number -ErrorAction SilentlyContinue).Count -ne 0) { throw 'VHD83_NOT_NEW_RAW' }
    $item.DiskNumber = $disk.Number
    $item.DiskUnique = $disk.UniqueId
    # No disk number is used to write. Each object is freshly attested from
    # the exact image; never select/clean/format a raw disk by number.
    $disk = Attest $item
    Initialize-Disk -InputObject $disk -PartitionStyle GPT -Confirm:$false | Out-Null
    $disk = Attest $item
    if ($disk.PartitionStyle -ne 'GPT') { throw 'VHD83_INIT_FAILED' }
    $partition = New-Partition -InputObject $disk -UseMaximumSize -AssignDriveLetter
    $disk = Attest $item
    $partitions = @(Get-Partition -DiskNumber $disk.Number | Where-Object { $_.PartitionNumber -eq $partition.PartitionNumber })
    if ($partitions.Count -ne 1 -or $partitions[0].DiskNumber -ne $disk.Number -or $partitions[0].DriveLetter -notmatch '^[A-Z]$' -or "$($partitions[0].DriveLetter):\" -eq $hostDrive.Name) { throw 'VHD83_PARTITION_REFUSED' }
    $partition = $partitions[0]
    $item.Letter = $partition.DriveLetter
    $item.PartitionNumber = $partition.PartitionNumber
    # Format only the exact newly created partition object; no volume-wide format.
    Format-Volume -Partition $partition -FileSystem NTFS -NewFileSystemLabel "DFU83-$name" -Confirm:$false | Out-Null
    $disk = Attest $item
    $partition = Get-Partition -DiskNumber $disk.Number -PartitionNumber $item.PartitionNumber
    $volumes = @($partition | Get-Volume)
    if ($volumes.Count -ne 1 -or $volumes[0].FileSystem -ne 'NTFS' -or $volumes[0].DriveLetter -ne $item.Letter -or $volumes[0].Size -gt $item.Size -or [string]::IsNullOrWhiteSpace($volumes[0].UniqueId)) { throw 'VHD83_VOLUME_REFUSED' }
    $item.VolumeUnique = $volumes[0].UniqueId
    $folder = "$($item.Letter):\dfu83-fixture"
    if (Test-Path -LiteralPath $folder) { throw 'VHD83_PREEXISTING_FIXTURE' }
    New-Item -ItemType Directory -Path $folder | Out-Null
    return $folder
}
function Attest-Volume([object] $item) {
    $disk = Attest $item
    $partition = Get-Partition -DiskNumber $disk.Number -PartitionNumber $item.PartitionNumber
    $volume = @($partition | Get-Volume)
    if ($volume.Count -ne 1 -or $partition.DriveLetter -ne $item.Letter -or $volume[0].UniqueId -ne $item.VolumeUnique -or $volume[0].FileSystem -ne 'NTFS') { throw 'VHD83_VOLUME_CHANGED' }
}
try {
    $env:DFU83_SOURCE = Make-Image 'source' 128MB
    $env:DFU83_DEST = Make-Image 'dest' 256MB
    if ($owned.Count -ne 2 -or $owned[0].DiskNumber -eq $owned[1].DiskNumber -or $owned[0].Letter -eq $owned[1].Letter -or $owned[0].VolumeUnique -eq $owned[1].VolumeUnique) { throw 'VHD83_NOT_DISTINCT' }
    foreach ($item in $owned) { Attest-Volume $item }
    $env:DFU83_HOST_ROOT = $root
    $env:DFU83_SOURCE_IMAGE = $owned[0].Path
    $env:DFU83_DEST_IMAGE = $owned[1].Path
    Write-Host 'VHD83_TWO_DISTINCT_ATTESTED_NTFS_IMAGES_128_256_MIB'
    cargo test --locked --manifest-path crates/diskforge-native/Cargo.toml --lib transfer::operations::tests::vhd_cloud::vhd83_capacity_and_crash -- --ignored --exact --nocapture
    if ($LASTEXITCODE -ne 0) { throw 'VHD83_TEST_FAILED' }
    foreach ($item in $owned) { Attest-Volume $item }
} finally {
    # Never attempt to repair or touch a different disk on an error. If
    # identification fails, stop and let the disposable runner tear down.
    foreach ($item in $owned) {
        if ((Image-FileId $item.Path) -ne $item.FileId) { throw 'VHD83_CLEANUP_IMAGE_CHANGED' }
        $vhd = Get-VHD -Path $item.Path
        if ($vhd.Attached) {
            $null = Attest $item
            Dismount-DiskImage -ImagePath $item.Path | Out-Null
        }
    }
    # Keep both backing files present until every attachment is gone, so
    # capacity and file-ID attestation still covers the full fixture set.
    foreach ($item in $owned) {
        $vhd = Get-VHD -Path $item.Path
        if ($vhd.Attached -or $vhd.DiskIdentifier -ne $item.Identifier -or (Image-FileId $item.Path) -ne $item.FileId) { throw 'VHD83_CLEANUP_REFUSED' }
        Remove-Item -LiteralPath $item.Path
        if (Test-Path -LiteralPath $item.Path) { throw 'VHD83_CLEANUP_FILE_REMAINS' }
    }
    $after = @(Get-Disk | Sort-Object Number | ForEach-Object { "$($_.Number)|$($_.UniqueId)|$($_.Size)|$($_.IsSystem)|$($_.IsBoot)|$($_.PartitionStyle)" })
    if (Compare-Object $initial $after) { throw 'VHD83_PHYSICAL_INVENTORY_CHANGED' }
    if (@(Get-ChildItem -LiteralPath $root -Force).Count -eq 0) { Remove-Item -LiteralPath $root }
    Write-Host 'VHD83_ATTESTED_IMAGES_DETACHED_AND_REMOVED_INVENTORY_UNCHANGED'
}
