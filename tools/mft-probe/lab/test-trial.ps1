# Transcript fixtures only. This script never invokes the lab runner.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/assert-trial.ps1"

if ((Get-LabRemountDecision $true $true) -cne 'read' -or
    (Get-LabRemountDecision $false $true) -cne 'diagnostic' -or
    (Get-LabRemountDecision $false $false) -cne 'fail') {
    throw 'Remount decision did not preserve the diagnostic and strict failure modes'
}

$bound = 'BOUND vhdx image disk partition guid serial device drive ntfs=98 marker=771'
$short = 'SHORT vhdx record=0 bytes=333 pending=false'
$pending = $short.Replace('false','true')
$prefix = 'TRACE us start=0 bound=2 short=5'
$trace = "$prefix gap=7 fault-observed=8 stop-request=9 kill-request=400009 kill-accepted=400011 exit-confirmed=400025"
$forced = 'STOP vhdx stage=event reason=gap code=15011 notified=false forced=true exited=true child=1'
$stop = 'STOP vhdx stage=access reason=identity code=1167 notified=true forced=false exited=true child=1'
$loss = 'STOP vhdx stage=event reason=source-lost code=995 notified=true forced=false exited=true child=1'
$done = 'DONE vhdx record=0 bytes=1024 opens=2 short=333 notified=false forced=false exited=true child=0'
Assert-LabTrial sample @($bound,'TRACE us start=0 bound=2 done=4 exit-confirmed=8',$done) 0 120
Assert-LabTrial gap-pending @($bound,$pending,$trace,$forced) 1 550
Assert-LabTrial loss-read @($bound,$short,"$prefix marker-777=6 subscription-closed=8 fault-observed=9 stop-request=10 notified=13 exit-confirmed=18",$loss) 1 120
$childFirst = "$prefix notified=9 fault-observed=10 binding-lost=11 exit-confirmed=20"
$parentFirst = "$prefix binding-lost=8 fault-observed=9 stop-request=10 notified=13 exit-confirmed=15"
Assert-LabTrial remount @($bound,$short,$childFirst,$stop) 1 150
Assert-LabTrial reuse @($bound,$short,$parentFirst,$stop) 1 150
Assert-LabTrial remount @($bound,$short,$childFirst.Replace(' binding-lost=11',''),$stop) 1 150
$tail = $forced.Replace('forced=true','forced=false').Replace('child=1','child=0')
Assert-LabTrial gap-tail @($bound,'TRACE us start=0 bound=2 done=4 exit-confirmed=8 gap=9 fault-observed=10',$tail) 1 150
$event = $forced.Replace('gap code=15011','storage code=772')
Assert-LabTrial stuck @($bound,$trace.Replace(' short=5 gap=7',' marker-fault=7'),$event) 1 550
$cooperative = 'fault-observed=9 stop-request=10 notified=13 exit-confirmed=18'
Assert-LabTrial gap @($bound,$short,"$prefix gap=8 $cooperative",$forced.Replace('false forced=true','true forced=false')) 1 120
Assert-LabTrial event @($bound,"TRACE us start=0 bound=2 marker-fault=7 $cooperative",$event.Replace('false forced=true','true forced=false')) 1 120
Assert-LabTrial revoke @($bound,"TRACE us start=0 bound=2 $cooperative",$loss.Replace('event reason=source-lost','monitor reason=requested')) 1 120
Assert-LabTrial loss @($bound,'TRACE us start=0 bound=2 done=4 exit-confirmed=8 fault-observed=10',$tail.Replace('gap code=15011','source-lost code=995')) 1 150
Assert-LabTrial tail @($bound,'TRACE us start=0 bound=2 done=4 exit-confirmed=8 marker-fault=9 fault-observed=10',$tail.Replace('gap code=15011','storage code=773')) 1 150
Assert-LabTrial pause @($bound,'TRACE us start=0 bound=2 done=1000020 exit-confirmed=1000030',$done) 0 1100
Assert-LabTrial unbind @($bound,$short,$childFirst,$stop) 1 150

function Assert-RejectedTranscript([string[]]$Transcript, [int]$Code, [string]$Name = 'gap-pending') {
    $next = $false
    try {
        Assert-LabTrial $Name $Transcript $Code 550
        $next = $true
    } catch { return }
    if ($next) { throw 'Unsafe transcript allowed another trial' }
}
$missing = $forced.Replace('exited=true child=1','exited=false child=unknown')
foreach ($code in 1,2) {
    if (Test-LabExit @($bound,$pending,$trace,$missing) $code) { throw 'Unconfirmed cleanup allowed' }
    Assert-RejectedTranscript @($bound,$pending,$trace,$missing) $code
}
Assert-RejectedTranscript @($bound,$pending,$trace,$forced) 2
Assert-RejectedTranscript @($bound,$pending,$trace.Replace(' exit-confirmed=400025',''),$forced) 1
Assert-RejectedTranscript @($bound,$pending,$trace.Replace('kill-request','kill-accepted'),$forced) 1
Assert-RejectedTranscript @($bound,$pending,$trace.Replace('400009','399999'),$forced) 1
Assert-RejectedTranscript @($bound,$pending,$trace.Replace('400025','400010'),$forced) 1
Assert-RejectedTranscript @($bound,$pending,$trace.Replace('gap=7 ','gap=7 gap=8 '),$forced) 1
Assert-RejectedTranscript @($bound,$pending,$trace,$forced.Replace('forced=true','forced=false')) 1
Assert-RejectedTranscript @($bound,$pending,$trace,$forced.Replace('15011','995')) 1
Assert-RejectedTranscript @($bound,$short,"$prefix stop-request=7 notified=9 exit-confirmed=10",$loss) 1 loss-read
Assert-RejectedTranscript @($bound,$short,"$prefix done=7 exit-confirmed=10",$done) 0 reuse
Assert-RejectedTranscript @($bound,$pending,$trace.Replace(' fault-observed=8',''),$forced) 1
Assert-RejectedTranscript @($bound,$pending,$trace.Replace('gap=7 fault-observed=8','fault-observed=7 gap=8'),$forced) 1
Assert-RejectedTranscript @($bound,$pending,$trace.Replace('gap=7','binding-lost=6 gap=7'),$forced) 1
Assert-RejectedTranscript @($bound,$short,$parentFirst.Replace(' binding-lost=8',''),$stop) 1 reuse
Assert-RejectedTranscript @($bound,$short,$childFirst.Replace('notified=9 fault-observed=10','fault-observed=9 notified=10'),$stop) 1 remount
Assert-RejectedTranscript @($bound,$short,$childFirst.Replace('notified=9','unknown=7 notified=9'),$stop) 1 remount
Assert-RejectedTranscript @($bound,$short,"$prefix marker-777=6 subscription-closed=7 stop-request=8 fault-observed=9 notified=10 exit-confirmed=11",$loss) 1 loss-read
Assert-RejectedTranscript @($bound,$short,"$prefix marker-777=6 subscription-closed=7 fault-observed=8 notified=9 stop-request=10 exit-confirmed=11",$loss) 1 loss-read
Assert-RejectedTranscript @($bound,'TRACE us start=0 bound=2 done=4 gap=5 exit-confirmed=8 fault-observed=10',$tail) 1 gap-tail
Assert-RejectedTranscript @($bound,'TRACE us start=0 bound=2 fault-observed=3 done=4 exit-confirmed=8',$done) 0 sample
Write-Host 'Trial gate passed 15 valid and 22 rejected transcripts.'

function New-LabRecord([long]$Id, [string]$Provider = 'Microsoft-Windows-Ntfs', [int]$Level = 4) {
    return [pscustomobject]@{ RecordId=$Id; LogName='System'; ProviderName=$Provider; Id=98; Level=$Level }
}
$rows = @((New-LabRecord 40),(New-LabRecord 41 'Other'),(New-LabRecord 42 'Microsoft-Windows-Ntfs' 3))
if ((Measure-LabNotices 40 $rows) -ne 0) { throw 'Stale or unrelated evidence counted' }
$rows += New-LabRecord 43
if ((Measure-LabNotices 40 $rows) -ne 1) { throw 'Missing fresh candidate' }
foreach ($bad in 'empty','missing-anchor','gap','duplicate','channel','overflow') {
    $records = @($rows)
    switch ($bad) {
        'empty' { $records = @() }
        'missing-anchor' { $records = $rows[1..3] }
        'gap' { $records = $rows[0,2,3] }
        'duplicate' { $records += New-LabRecord 43 }
        'channel' { $records += New-LabRecord 44; $records[-1].LogName = 'Application' }
        'overflow' { $records = @(40..296 | ForEach-Object { New-LabRecord $_ }) }
    }
    try { $null = Measure-LabNotices 40 $records } catch { continue }
    throw "Unsafe mount query accepted: $bad"
}
Write-Host 'Mount query passed 2 valid and 6 rejected sequences.'
