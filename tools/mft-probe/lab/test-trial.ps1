# Transcript fixtures only. This script never invokes the lab runner.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/assert-trial.ps1"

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
Assert-LabTrial remount @($bound,$short,"$prefix notified=9 exit-confirmed=20",$stop) 1 150
Assert-LabTrial reuse @($bound,$short,"$prefix binding-lost=8 stop-request=10 notified=13 exit-confirmed=15",$stop) 1 150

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
Write-Host 'Trial gate passed 5 valid and 12 rejected transcripts.'
