# Pure transcript checks. No Windows device or process APIs.
function Measure-LabNotices([long]$Anchor, [object[]]$Records) {
    # The first row must be the pre-mount cursor itself, even on a quiet log.
    if ($Anchor -le 0 -or !$Records.Count -or $Records.Count -gt 256) { throw 'Unbounded or empty mount query' }
    $count = 0
    for ($i = 0; $i -lt $Records.Count; $i++) {
        $item = $Records[$i]
        if ($item.LogName -cne 'System' -or $item.RecordId -ne ($Anchor + $i)) { throw 'Mount query gap' }
        if ($i -gt 0 -and $item.ProviderName -ceq 'Microsoft-Windows-Ntfs' -and
            $item.Id -eq 98 -and $item.Level -eq 4) { $count++ }
    }
    return $count
}

function Get-LabRemountDecision([bool]$HasNotice, [bool]$DiagnosticOnly) {
    if ($HasNotice) { return 'read' }
    if ($DiagnosticOnly) { return 'diagnostic' }
    return 'fail'
}

function Test-LabExit([string[]]$Lines, [int]$ExitCode) {
    return ($ExitCode -in 0,1 -and $Lines.Count -ge 3 -and
        $Lines[-1] -cmatch '^(DONE|STOP) vhdx .* exited=true child=[0-9]+$' -and
        $Lines[-2] -cmatch '^TRACE us .* exit-confirmed=[0-9]+( |$)')
}

function Assert-LabOrder([hashtable]$Seen, [string[]]$Steps) {
    $last = 0
    foreach ($step in $Steps) {
        if (!$Seen.ContainsKey($step) -or $Seen[$step] -le $last) { throw "Missing or misordered $step" }
        $last = $Seen[$step]
    }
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
    $allowed = @('start','bound','exit-confirmed','done','notified')
    if ($during) { $allowed += 'short' }
    if ($forced) { $allowed += 'kill-request','kill-accepted' }
    if ($ExitCode -eq 1) {
        $allowed += 'fault-observed'
        $tail = $Case -in 'gap-tail','tail','loss'
        $identityFault = $Case -in 'remount','reuse','unbind'
        if ($identityFault) { $allowed += 'binding-lost' }
        if ($tail) {
            Assert-LabOrder $seen 'exit-confirmed','fault-observed'
        } elseif ($identityFault -and !$seen['stop-request']) {
            # A worker may detect the lost binding before the event thread.
            Assert-LabOrder $seen 'short','notified','fault-observed'
        } else {
            $allowed += 'stop-request'
            Assert-LabOrder $seen 'fault-observed','stop-request','exit-confirmed'
            if ($seen['notified']) { Assert-LabOrder $seen 'stop-request','notified' }
            if ($identityFault) { Assert-LabOrder $seen 'short','binding-lost','fault-observed' }
        }
        if ($Case -like 'gap*') {
            $allowed += 'gap'
            $before = if ($tail) { 'exit-confirmed' } else { 'short' }
            Assert-LabOrder $seen $before,'gap','fault-observed'
        } elseif ($Case -eq 'loss-read') {
            $allowed += 'marker-777','subscription-closed'
            Assert-LabOrder $seen 'short','marker-777','subscription-closed','fault-observed'
        } elseif ($Case -in 'event','stuck','tail') {
            $allowed += 'marker-fault'
            Assert-LabOrder $seen 'marker-fault','fault-observed'
            if ($tail) { Assert-LabOrder $seen 'exit-confirmed','marker-fault' }
        }
    }
    foreach ($key in $seen.Keys) {
        if ($key -cnotin $allowed) { throw "Unexpected $Case trace entry" }
    }
}
