# Pure transcript checks. No Windows device or process APIs.
function Test-LabExit([string[]]$Lines, [int]$ExitCode) {
    return ($ExitCode -in 0,1 -and $Lines.Count -ge 3 -and
        $Lines[-1] -cmatch '^(DONE|STOP) vhdx .* exited=true child=[0-9]+$' -and
        $Lines[-2] -cmatch '^TRACE us .* exit-confirmed=[0-9]+( |$)')
}

function Assert-LabTrial {
    param([string]$Case, [string[]]$Lines, [int]$ExitCode, [long]$Elapsed)
    if (!(Test-LabExit $Lines $ExitCode)) {
        throw "Unconfirmed exit in $Case. Stop all trials."
    }
    $clean = 'DONE vhdx record=0 bytes=1024 opens=2 short=333 notified=false forced=false exited=true child=0'
    $identity = 'STOP vhdx stage=access reason=identity code=1167 notified=true forced=false exited=true child=1'
    $results = @{
        sample = $clean
        pause = $clean
        revoke = 'STOP vhdx stage=monitor reason=requested code=995 notified=true forced=false exited=true child=1'
        event = 'STOP vhdx stage=event reason=storage code=772 notified=true forced=false exited=true child=1'
        tail = 'STOP vhdx stage=event reason=storage code=773 notified=false forced=false exited=true child=0'
        loss = 'STOP vhdx stage=event reason=source-lost code=995 notified=false forced=false exited=true child=0'
        stuck = 'STOP vhdx stage=event reason=storage code=772 notified=false forced=true exited=true child=1'
        gap = 'STOP vhdx stage=event reason=gap code=15011 notified=true forced=false exited=true child=1'
        'gap-tail' = 'STOP vhdx stage=event reason=gap code=15011 notified=false forced=false exited=true child=0'
        'gap-pending' = 'STOP vhdx stage=event reason=gap code=15011 notified=false forced=true exited=true child=1'
        'loss-read' = 'STOP vhdx stage=event reason=source-lost code=995 notified=true forced=false exited=true child=1'
        unbind = $identity
        remount = $identity
        reuse = $identity
    }
    $during = $Case -in 'gap','gap-pending','loss-read','unbind','remount','reuse'
    $checkpoint = 'SHORT vhdx record=0 bytes=333 pending=' + ($Case -eq 'gap-pending').ToString().ToLowerInvariant()
    if (!$results.ContainsKey($Case) -or $ExitCode -ne [int]($results[$Case] -ne $clean) -or
        $Lines.Count -ne (3 + [int]$during) -or $Lines[-1] -cne $results[$Case] -or
        $Lines[0] -cne 'BOUND vhdx image disk partition guid serial device drive ntfs=98 marker=771' -or
        ($during -and $Lines[1] -cne $checkpoint) -or ($Case -eq 'pause' -and $Elapsed -lt 1000) -or
        $Lines[-2] -cnotmatch '^TRACE us start=0 bound=[0-9]+( [a-z0-9-]+=[0-9]+)+$') {
        throw "Unexpected $Case result. Stop all trials."
    }
    $seen = @{}
    $times = @{}
    $previous = 0L
    $order = 0
    foreach ($entry in $Lines[-2].Substring(9).Split(' ')) {
        $key, $value = $entry.Split('=')
        if ($seen.ContainsKey($key) -or [long]$value -lt $previous) { throw "Invalid $Case trace" }
        $previous = [long]$value
        $times[$key] = $previous
        $seen[$key] = ++$order
    }
    $forced = $Case -in 'stuck','gap-pending'
    if (!$seen['exit-confirmed'] -or $seen.ContainsKey('short') -ne $during -or
        $seen.ContainsKey('notified') -ne ($Lines[-1] -cmatch ' notified=true ') -or
        $seen.ContainsKey('kill-request') -ne $forced -or $seen.ContainsKey('kill-accepted') -ne $forced -or
        $seen['kill-failed'] -or ($during -and $seen['done']) -or
        ($during -and $seen['short'] -ge $seen['exit-confirmed']) -or
        $seen.ContainsKey('done') -ne ($Lines[-1] -cmatch ' child=0$')) { throw "Incomplete $Case trace" }
    if ($forced -and ($Elapsed -lt 400 -or $Elapsed -ge 4000 -or !$seen['stop-request'] -or
        $seen['stop-request'] -ge $seen['kill-request'] -or $seen['kill-request'] -ge $seen['kill-accepted'] -or
        $seen['kill-accepted'] -ge $seen['exit-confirmed'] -or
        $times['kill-request'] - $times['stop-request'] -lt 400000)) { throw 'Unproven termination sequence' }
    if ($Case -like 'gap*' -and !$seen['gap']) { throw 'Missing gap observation' }
    if ($Case -eq 'loss-read' -and (!$seen['marker-777'] -or !$seen['subscription-closed'] -or
        !$seen['stop-request'] -or $seen['marker-777'] -ge $seen['subscription-closed'] -or
        $seen['subscription-closed'] -ge $seen['stop-request'] -or
        $seen['stop-request'] -ge $seen['exit-confirmed'])) { throw 'Unproven subscription loss' }
}
