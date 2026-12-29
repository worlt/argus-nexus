# Run only from the manual, hosted Windows job after creation of the main VHDX.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -cne 'true' -or $env:GITHUB_REPOSITORY -cne 'worlt/argus-nexus' -or
    $env:GITHUB_EVENT_NAME -cne 'workflow_dispatch' -or $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or
    $env:RUNNER_OS -cne 'Windows' -or $env:ARGUS_LAB -cne 'vhdx-sample' -or $env:ARGUS_MFT_SOURCE -ne 'created' -or
    $env:GITHUB_RUN_ID -notmatch '^[1-9][0-9]*$' -or $env:GITHUB_RUN_ATTEMPT -notmatch '^[1-9][0-9]*$') {
    throw 'Hosted VM required'
}
$vm = Get-CimInstance Win32_ComputerSystem
if (!$vm.HypervisorPresent -or $vm.Model -ne 'Virtual Machine' -or $vm.Manufacturer -ne 'Microsoft Corporation' -or
    $env:SystemDrive -in 'R:', 'S:') { throw 'Unexpected machine' }
. "$PSScriptRoot/assert-trial.ps1"
$exe = 'tools/mft-probe/target/release/mft-probe-offline.exe'
$stem = Join-Path $env:RUNNER_TEMP "argus-mft-$env:GITHUB_RUN_ID-$env:GITHUB_RUN_ATTEMPT"
$primary = "$stem.vhdx"
$peer = "$stem-peer.vhdx"
$originalVolume = $env:EXPECTED_VOLUME
if ($env:ARGUS_MFT_IMAGE -ne $primary -or $env:TEST_DRIVE -ne 'R' -or !$originalVolume -or
    [int]$env:EXPECTED_DISK -le 0 -or $env:EXPECTED_PARTITION -ne '1') { throw 'Missing initial identity' }
if (($env:ARGUS_REMOUNT_ONLY -eq 'true' -and $env:ARGUS_DELIVERY_ONLY -eq 'true') -or
    ($env:ARGUS_DIRTY_REMOUNT_ONLY -eq 'true' -and
        ($env:ARGUS_REMOUNT_ONLY -eq 'true' -or $env:ARGUS_DELIVERY_ONLY -eq 'true'))) {
    throw 'Conflicting trials'
}

function Write-LabEvidence([string]$Message) {
    Write-Host $Message
    $Message | Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY
}

function Get-LabPartition([string]$ImagePath, [string]$Letter, [string]$Guid, [int]$Number) {
    if ($ImagePath -notin $primary,$peer) { throw 'Unknown image' }
    $image = Get-DiskImage -ImagePath $ImagePath
    if (!$image.Attached -or $image.ImagePath -ne $ImagePath) { throw 'Detached or wrong image' }
    $disks = @($image | Get-Disk)
    $disk = $disks[0]
    if ($disks.Count -ne 1 -or $disk.IsSystem -or $disk.IsBoot -or $disk.IsOffline -or
        $disk.Number -le 0 -or ($Number -and $disk.Number -ne $Number) -or
        $disk.Size -ne 256MB -or $disk.LogicalSectorSize -ne 512) { throw 'Unexpected disk' }
    if ($ImagePath -eq $primary -and (Test-Path -LiteralPath "$stem.detached") -and
        $disk.IsReadOnly -ne $true) { throw 'Remounted disk must be read-only' }
    $parts = @($disk | Get-Partition)
    $part = $parts[0]
    if ($parts.Count -ne 1 -or $part.DiskNumber -ne $disk.Number -or $part.PartitionNumber -ne 1 -or
        ($Letter -and ($part.DriveLetter -ne $Letter -or $part.AccessPaths -notcontains "$($Letter):\")) -or
        (!$Letter -and ($part.AccessPaths -match '^[A-Za-z]:\\'))) { throw 'Unexpected partition' }
    $volumes = @($part | Get-Volume)
    $vol = $volumes[0]
    if ($volumes.Count -ne 1 -or !$vol.UniqueId -or ($Guid -and $vol.UniqueId -ne $Guid) -or
        $vol.FileSystem -ne 'NTFS' -or $vol.FileSystemLabel -ne 'ArgusSpaceTest' -or
        $vol.AllocationUnitSize -ne 4096) { throw 'Unexpected volume' }
    return $part
}

function Get-LabCursor {
    $id = (Get-WinEvent -LogName System -MaxEvents 1).RecordId
    if ($id -le 0) { throw 'Invalid System cursor' }
    return [string]$id
}

function Assert-LabMarkers([string]$Expected) {
    $filter = "*[System[Provider[@Name='ArgusMftLab'] and EventRecordID > $env:LAB_CURSOR]]"
    $ids = @(Get-WinEvent -LogName System -FilterXPath $filter -Oldest).Id -join ','
    if ($ids -ne $Expected) { throw "Unexpected System markers $ids" }
    Write-LabEvidence "Independent System check $ids"
}

function Set-LabPin([string]$Phase, [string]$ImagePath, [string]$Letter, [string]$Guid, [int]$Number, [string]$After) {
    $part = Get-LabPartition $ImagePath $Letter $Guid $Number
    $env:ARGUS_MFT_PHASE = $Phase
    $env:ARGUS_MFT_IMAGE = $ImagePath
    $env:TEST_DRIVE = $Letter
    $env:EXPECTED_DISK = [string]$part.DiskNumber
    $env:EXPECTED_VOLUME = ($part | Get-Volume).UniqueId
    $env:LAB_AFTER_RECORD = $After
    $env:LAB_CURSOR = Get-LabCursor
    $line = @(& $exe vhdx-pin)
    if ($LASTEXITCODE -ne 0 -or $line.Count -ne 1 -or
        $line[0] -cne 'PIN vhdx image disk partition guid serial device drive ntfs=98 marker=771') {
        $line | Write-Host
        throw "Refused $Phase binding"
    }
    Write-LabEvidence "$Phase $($line[0])"
}

function Assert-LabRefusal {
    # Metadata only. Even a faulty comparison cannot open a raw reader.
    $line = @(& $exe vhdx-check)
    if ($LASTEXITCODE -ne 1 -or $line.Count -ne 1 -or
        $line[0] -cne 'STOP offline stage=open reason=io code=1167') { throw 'Expected a binding mismatch' }
}

function Invoke-LabTrial([string]$Case) {
    $part = Get-LabPartition $primary 'R' $originalVolume $env:EXPECTED_DISK
    $env:LAB_CURSOR = Get-LabCursor
    $inject = $Case -in 'unbind','remount','reuse'
    $attempted = $false
    $changed = $false
    $null = New-Item -Path "$stem.active" -ItemType File
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $lines = @(& $exe vhdx-lab $Case | ForEach-Object {
        $line = $_
        if ($inject -and !$attempted -and $line -ceq 'SHORT vhdx record=0 bytes=333 pending=false') {
            $attempted = $true
            try {
                $at = $timer.ElapsedMilliseconds
                if ($Case -eq 'remount') {
                    Dismount-DiskImage -ImagePath $primary -ErrorAction Stop | Out-Null
                } else {
                    Remove-PartitionAccessPath -InputObject $part -AccessPath 'R:\' -Confirm:$false -ErrorAction Stop
                }
                $changed = $true
                $returned = $timer.ElapsedMilliseconds
            } catch {
                # Do not break the output pipeline before the supervisor reports exit.
                Write-Warning "Owned image change failed during $Case"
            }
        }
        $line
    })
    $code = $LASTEXITCODE
    $timer.Stop()
    $lines | Write-Host
    Assert-LabTrial $Case $lines $code $timer.ElapsedMilliseconds
    # A plausible final line is insufficient to allow any device operation.
    Remove-Item -LiteralPath "$stem.active" -Force
    Write-LabEvidence "$Case ($($timer.ElapsedMilliseconds) ms) exit=$code $($lines[-1])"
    Write-LabEvidence "$Case $($lines[-2])"
    if ($inject) {
        if (!$changed) { throw 'Missing controlled change' }
        Write-LabEvidence "$Case host change requested at $at ms, returned at $returned ms from supervisor launch."
        if ($Case -eq 'remount') {
            if ((Get-DiskImage -ImagePath $primary).Attached) { throw 'Image did not detach' }
        } else {
            $null = Get-LabPartition $primary '' $originalVolume $env:EXPECTED_DISK
        }
    }
    if ($Case -like 'gap*') { Assert-LabMarkers '771,775,776' }
    if ($Case -eq 'loss-read') { Assert-LabMarkers '771,777' }
}

function Restore-LabLetter([int]$Number) {
    $part = Get-LabPartition $primary '' $originalVolume $Number
    if (Get-PSDrive -Name R -ErrorAction SilentlyContinue) { throw 'R already in use' }
    Add-PartitionAccessPath -InputObject $part -AccessPath 'R:\' -ErrorAction Stop
    $null = Get-LabPartition $primary 'R' $originalVolume $part.DiskNumber
}

function Set-LabDirty {
    if ($env:ARGUS_DIRTY_REMOUNT_ONLY -ne 'true') { return }
    $before = @(& fsutil.exe dirty query 'R:')
    if ($LASTEXITCODE -ne 0 -or $before.Count -eq 0) { throw 'Could not query NTFS dirty state' }
    & fsutil.exe dirty set 'R:' | Write-Host
    if ($LASTEXITCODE -ne 0) { throw 'Could not mark the dedicated NTFS volume dirty' }
    $after = @(& fsutil.exe dirty query 'R:')
    if ($LASTEXITCODE -ne 0 -or $after.Count -eq 0 -or ($after -notmatch 'is dirty')) {
        throw 'NTFS dirty state was not confirmed'
    }
    Write-LabEvidence 'Dedicated NTFS volume was marked dirty for the remount-condition trial.'
}

function Wait-LabMountNotice([long]$Anchor) {
    # No worker is alive. This independent count never authorizes the disk.
    # The native pin still requires the exact new device in event 98.
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $query = "*[System[EventRecordID >= $Anchor]]"
    do {
        $rows = @(Get-WinEvent -LogName System -FilterXPath $query -Oldest -MaxEvents 257 -ErrorAction Stop)
        try {
            $count = Measure-LabNotices $Anchor $rows
        } finally {
            foreach ($row in $rows) { $row.Dispose() }
        }
        if ($count -or $timer.ElapsedMilliseconds -ge 8000) { break }
        Start-Sleep -Milliseconds 250
    } while ($true)
    Write-LabEvidence "Independent mount query elapsed-ms=$($timer.ElapsedMilliseconds) following=$($rows.Count-1) ntfs98-candidates=$count"
    return ($count -gt 0)
}

function Invoke-LabRemount {
    Set-LabDirty
    Invoke-LabTrial remount
    # The supervisor confirmed exit and the disk image is detached. Check
    # both VHDX IDs before a new attachment can change any metadata.
    $offline = @(& $exe vhdx-detached)
    if ($LASTEXITCODE -ne 0 -or $offline.Count -ne 1 -or
        $offline[0] -cne 'DETACHED vhdx offline image creation') { throw 'Detached identity not proven' }
    Write-LabEvidence $offline[0]
    $afterMount = Get-LabCursor
    Mount-DiskImage -ImagePath $primary -Access ReadOnly -NoDriveLetter -ErrorAction Stop | Out-Null
    Restore-LabLetter 0
    Assert-LabRefusal
    Write-LabEvidence 'Read-only mount checked. Original pin refused before worker launch.'
    $hasNotice = Wait-LabMountNotice $afterMount
    $decision = Get-LabRemountDecision $hasNotice ($env:ARGUS_DIRTY_REMOUNT_ONLY -eq 'true')
    if ($decision -eq 'diagnostic') {
        Write-LabEvidence 'Dirty remount diagnostic complete: no new NTFS 98 was observed. Binding stayed rejected and no remount read was started.'
        return
    }
    if ($decision -eq 'fail') { throw 'No new NTFS 98 observed after read-only remount' }
    Set-LabPin remounted $primary R $originalVolume 0 $afterMount
    Invoke-LabTrial sample
}

$afterOriginal = $env:LAB_AFTER_RECORD
Set-LabPin original $primary R $originalVolume $env:EXPECTED_DISK $afterOriginal
$originalNumber = [int]$env:EXPECTED_DISK
$env:EXPECTED_DISK = [string]($originalNumber + 1000)
Assert-LabRefusal
$env:EXPECTED_DISK = [string]$originalNumber
Write-LabEvidence 'Rejected wrong disk before worker launch.'

function Test-LabDelivery {
    Invoke-LabTrial loss-read
    $null = Get-LabPartition $primary R $originalVolume $originalNumber
    $env:LAB_CURSOR = Get-LabCursor
    $window = @(& $exe vhdx-window)
    $code = $LASTEXITCODE
    $window | Write-Host
    Assert-LabMarkers '775,776'
    if ($code -eq 0 -and $window.Count -eq 1 -and $window[0] -ceq 'WINDOW vhdx replay=775 live=776') {
        Write-LabEvidence 'Observer gap after confirmed exit. Replayed 775 and received 776 live. No driver loss inferred.'
        return $true
    }
    if ($code -eq 1 -and $window.Count -eq 1 -and $window[0] -ceq 'STOP offline stage=event reason=source-lost code=995') {
        Write-LabEvidence 'Observer did not prove live delivery. This job will fail.'
        return $false
    }
    throw 'Unexpected observer result'
}

if ($env:ARGUS_DELIVERY_ONLY -eq 'true') {
    if (!(Test-LabDelivery)) { throw 'Live event delivery not proven' }
    exit 0
}
if ($env:ARGUS_REMOUNT_ONLY -eq 'true') {
    Invoke-LabRemount
    exit 0
}
if ($env:ARGUS_DIRTY_REMOUNT_ONLY -eq 'true') {
    Invoke-LabRemount
    exit 0
}
Invoke-LabTrial sample

# This second new VHDX is never used for raw reading. Its only purpose is
# to occupy the old letter and prove that the primary pin rejects it.
if ((Test-Path -LiteralPath $peer) -or (Get-PSDrive -Name S -ErrorAction SilentlyContinue)) {
    throw 'Peer path or letter in use'
}
"ARGUS_MFT_PEER=$peer" | Add-Content -LiteralPath $env:GITHUB_ENV
$commands = @"
create vdisk file="$peer" maximum=256 type=expandable
select vdisk file="$peer"
attach vdisk
create partition primary
format fs=ntfs unit=4096 quick label=ArgusSpaceTest
assign letter=S
exit
"@
$scriptPath = "$stem-peer.txt"
Set-Content -LiteralPath $scriptPath -Value $commands -Encoding ascii
$afterPeer = Get-LabCursor
& diskpart.exe /s $scriptPath
if ($LASTEXITCODE -ne 0) { throw 'Dedicated peer setup failed' }
Set-LabPin peer $peer S '' 0 $afterPeer
$peerNumber = [int]$env:EXPECTED_DISK
$peerVolume = $env:EXPECTED_VOLUME
if ($peerVolume -eq $originalVolume -or $peerNumber -eq $originalNumber) { throw 'Peer not distinct' }

function Select-LabPrimary {
    $env:ARGUS_MFT_PHASE = 'original'
    $env:ARGUS_MFT_IMAGE = $primary
    $env:TEST_DRIVE = 'R'
    $env:EXPECTED_DISK = [string]$originalNumber
    $env:EXPECTED_VOLUME = $originalVolume
    $env:LAB_AFTER_RECORD = $afterOriginal
}
Select-LabPrimary
Invoke-LabTrial reuse
$other = Get-LabPartition $peer S $peerVolume $peerNumber
Set-Partition -InputObject $other -NewDriveLetter R -Confirm:$false
Set-LabPin reused $peer R $peerVolume $peerNumber $afterPeer
Select-LabPrimary
$null = Get-LabPartition $primary '' $originalVolume $originalNumber
Assert-LabRefusal
Write-LabEvidence 'Replacement reached R. Old binding rejected with 1167 before any worker launch.'
$other = Get-LabPartition $peer R $peerVolume $peerNumber
Set-Partition -InputObject $other -NewDriveLetter S -Confirm:$false
$null = Get-LabPartition $peer S $peerVolume $peerNumber
Restore-LabLetter $originalNumber

# The independent window has no reader. Even when live delivery times out,
# the remount trial must establish a fresh subscription and its own marker.
$delivered = Test-LabDelivery

# Detach last. A rejected new mount never permits any further device trial.
Invoke-LabRemount
if (!$delivered) { throw 'Live delivery across the controlled subscription gap not proven' }
