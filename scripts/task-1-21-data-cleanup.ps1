param(
  [Parameter(Mandatory = $true)][string]$Executable,
  [Parameter(Mandatory = $true)][string]$Identifier,
  [Parameter(Mandatory = $true)][string]$ReportPath
)

$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -and $env:ARGUS_DISPOSABLE_MACHINE -ne '1') {
  throw 'Task 1.21 data cleanup runs only on a disposable machine.'
}
if (-not (Test-Path -LiteralPath 'resources/nexus-identity.json' -PathType Leaf)) {
  throw 'The Nexus identity contract is missing.'
}
$identityContract = Get-Content -LiteralPath 'resources/nexus-identity.json' -Raw | ConvertFrom-Json
if ($Identifier -ne $identityContract.formalIdentifier) {
  throw 'Refusing to test a non-formal Nexus identity.'
}
if (-not (Test-Path -LiteralPath $Executable -PathType Leaf)) {
  throw 'The installed Nexus executable is missing.'
}

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;

public static class NexusRestrictedProcess {
    [StructLayout(LayoutKind.Sequential)]
    public struct SID_AND_ATTRIBUTES { public IntPtr Sid; public uint Attributes; }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct STARTUPINFO {
        public uint cb;
        [MarshalAs(UnmanagedType.LPWStr)]
        public string lpReserved;
        [MarshalAs(UnmanagedType.LPWStr)]
        public string lpDesktop;
        [MarshalAs(UnmanagedType.LPWStr)]
        public string lpTitle;
        public uint dwX, dwY, dwXSize, dwYSize, dwXCountChars, dwYCountChars, dwFillAttribute, dwFlags;
        public ushort wShowWindow, cbReserved2;
        public IntPtr lpReserved2, hStdInput, hStdOutput, hStdError;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct PROCESS_INFORMATION {
        public IntPtr hProcess, hThread;
        public uint dwProcessId, dwThreadId;
    }

    [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr LocalFree(IntPtr memory);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool ConvertStringSidToSid(string text, out IntPtr sid);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool CreateRestrictedToken(
        IntPtr existing, uint flags, uint disableCount, SID_AND_ATTRIBUTES[] disableSids,
        uint deletePrivilegeCount, IntPtr deletePrivileges, uint restrictedSidCount,
        IntPtr restrictedSids, out IntPtr restrictedToken);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool DuplicateTokenEx(
        IntPtr existing, uint access, IntPtr attributes, int impersonationLevel,
        int tokenType, out IntPtr duplicateToken);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool CheckTokenMembership(
        IntPtr token, IntPtr sid, out bool isMember);
    [DllImport("userenv.dll", SetLastError = true)] static extern bool CreateEnvironmentBlock(
        out IntPtr environment, IntPtr token, bool inherit);
    [DllImport("userenv.dll", SetLastError = true)] static extern bool DestroyEnvironmentBlock(IntPtr environment);
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool CreateProcessAsUser(
        IntPtr token, string application, StringBuilder commandLine, IntPtr processAttributes,
        IntPtr threadAttributes, bool inheritHandles, uint creationFlags, IntPtr environment,
        string currentDirectory, ref STARTUPINFO startup, out PROCESS_INFORMATION processInfo);
    [DllImport("kernel32.dll", SetLastError = true)] static extern uint WaitForSingleObject(IntPtr handle, uint milliseconds);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool GetExitCodeProcess(IntPtr process, out uint exitCode);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool TerminateProcess(IntPtr process, uint exitCode);

    static Exception LastError(string operation) { return new Win32Exception(Marshal.GetLastWin32Error(), operation); }

    public static uint Run(string application, string workingDirectory, out bool adminMembershipEnabled) {
        IntPtr source = IntPtr.Zero, restricted = IntPtr.Zero, membershipToken = IntPtr.Zero;
        IntPtr adminSid = IntPtr.Zero, environment = IntPtr.Zero;
        PROCESS_INFORMATION process = new PROCESS_INFORMATION();
        try {
            if (!OpenProcessToken(GetCurrentProcess(), 0x000F01FF, out source)) throw LastError("OpenProcessToken");
            if (!ConvertStringSidToSid("S-1-5-32-544", out adminSid)) throw LastError("ConvertStringSidToSid");
            SID_AND_ATTRIBUTES[] disabled = new SID_AND_ATTRIBUTES[] {
                new SID_AND_ATTRIBUTES { Sid = adminSid, Attributes = 0 }
            };
            if (!CreateRestrictedToken(source, 0x1, 1, disabled, 0, IntPtr.Zero, 0, IntPtr.Zero, out restricted))
                throw LastError("CreateRestrictedToken");
            if (!DuplicateTokenEx(restricted, 0xC, IntPtr.Zero, 2, 2, out membershipToken))
                throw LastError("DuplicateTokenEx");
            if (!CheckTokenMembership(membershipToken, adminSid, out adminMembershipEnabled))
                throw LastError("CheckTokenMembership");
            if (adminMembershipEnabled) throw new InvalidOperationException("The child token still has Administrators membership enabled.");
            if (!CreateEnvironmentBlock(out environment, restricted, false)) throw LastError("CreateEnvironmentBlock");

            STARTUPINFO startup = new STARTUPINFO();
            startup.cb = (uint)Marshal.SizeOf(typeof(STARTUPINFO));
            StringBuilder commandLine = new StringBuilder("\"" + application + "\" --argus-nexus-data-remove");
            if (!CreateProcessAsUser(restricted, application, commandLine, IntPtr.Zero, IntPtr.Zero,
                false, 0x08000400, environment, workingDirectory, ref startup, out process))
                throw LastError("CreateProcessAsUser");

            uint wait = WaitForSingleObject(process.hProcess, 120000);
            if (wait == 0x00000102) {
                TerminateProcess(process.hProcess, 1460);
                WaitForSingleObject(process.hProcess, 10000);
                throw new TimeoutException("Nexus data cleanup did not finish within 120 seconds.");
            }
            if (wait != 0) throw LastError("WaitForSingleObject");
            uint exitCode;
            if (!GetExitCodeProcess(process.hProcess, out exitCode)) throw LastError("GetExitCodeProcess");
            return exitCode;
        } finally {
            if (process.hThread != IntPtr.Zero) CloseHandle(process.hThread);
            if (process.hProcess != IntPtr.Zero) CloseHandle(process.hProcess);
            if (environment != IntPtr.Zero) DestroyEnvironmentBlock(environment);
            if (membershipToken != IntPtr.Zero) CloseHandle(membershipToken);
            if (restricted != IntPtr.Zero) CloseHandle(restricted);
            if (source != IntPtr.Zero) CloseHandle(source);
            if (adminSid != IntPtr.Zero) LocalFree(adminSid);
        }
    }
}
'@

$roamingBase = $env:APPDATA
$localBase = $env:LOCALAPPDATA
$profilePath = $env:USERPROFILE
$roamingRoot = Join-Path $roamingBase $Identifier
$localRoot = Join-Path $localBase $Identifier
$externalRoot = Join-Path $env:RUNNER_TEMP "task-1-21-cleanup-external-$([guid]::NewGuid().ToString('N'))"
$history = Join-Path $roamingRoot 'custom-history'
$junction = Join-Path $roamingRoot 'linked-outside'
$report = [ordered]@{
  result = 'failed'
  method = 'ephemeral runner profile with a restricted child token'
  account = [Security.Principal.WindowsIdentity]::GetCurrent().Name
  accountBelongsToAdministrators = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
  administratorMembershipEnabledInChildToken = $null
  dataRootsWereAbsent = $false
  cleanup = 'failed'
}
$createdRoaming = $false
$createdLocal = $false
$createdExternal = $false
$createdJunction = $false
$failure = $null
$cleanupErrors = @()

try {
  if (-not $roamingBase -or -not $localBase -or -not $profilePath) { throw 'Could not resolve the runner account profile folders.' }
  if ((Test-Path -LiteralPath $roamingRoot) -or (Test-Path -LiteralPath $localRoot) -or (Test-Path -LiteralPath $externalRoot)) {
    throw 'Refusing to modify pre-existing Nexus or external data paths.'
  }
  $report.dataRootsWereAbsent = $true
  New-Item -ItemType Directory -Path $history -Force | Out-Null
  $createdRoaming = $true
  New-Item -ItemType Directory -Path $localRoot | Out-Null
  $createdLocal = $true
  New-Item -ItemType Directory -Path $externalRoot | Out-Null
  $createdExternal = $true
  Set-Content -LiteralPath (Join-Path $history 'preserve.txt') -Value 'custom history' -NoNewline
  Set-Content -LiteralPath (Join-Path $localRoot 'remove.txt') -Value 'Nexus local fixture' -NoNewline
  Set-Content -LiteralPath (Join-Path $externalRoot 'preserve.txt') -Value 'external target' -NoNewline
  $externalHash = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $externalRoot 'preserve.txt')).Hash
  [IO.File]::WriteAllText((Join-Path $roamingRoot 'settings.json'), (@{ historyDir = $history } | ConvertTo-Json -Compress), [Text.UTF8Encoding]::new($false))
  Set-Content -LiteralPath (Join-Path $roamingRoot 'remove.txt') -Value 'Nexus roaming fixture' -NoNewline
  New-Item -ItemType Junction -Path $junction -Target $externalRoot | Out-Null
  $createdJunction = $true

  $adminMembershipEnabled = $true
  $exitCode = [NexusRestrictedProcess]::Run((Resolve-Path -LiteralPath $Executable).Path, (Split-Path -Parent $Executable), [ref]$adminMembershipEnabled)
  $report.administratorMembershipEnabledInChildToken = $adminMembershipEnabled
  $report.binaryExitCode = $exitCode
  if ($exitCode -ne 0) { throw "Nexus data cleanup exited with $exitCode." }
  if (-not (Test-Path -LiteralPath (Join-Path $history 'preserve.txt'))) { throw 'Custom history was not preserved.' }
  if ((Test-Path -LiteralPath (Join-Path $roamingRoot 'settings.json')) -or (Test-Path -LiteralPath (Join-Path $roamingRoot 'remove.txt'))) { throw 'Nexus roaming data was not removed.' }
  if (Test-Path -LiteralPath $localRoot) { throw 'Nexus local data was not removed.' }
  if (Test-Path -LiteralPath $junction) { throw 'The Nexus-owned junction was not removed.' }
  if ((Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $externalRoot 'preserve.txt')).Hash -ne $externalHash) { throw 'Cleanup changed the external target.' }
  $report.result = 'passed'
  $report.customHistoryPreserved = $true
  $report.nexusRoamingDataRemoved = $true
  $report.nexusLocalDataRemoved = $true
  $report.junctionRemovedWithoutFollowingIt = $true
  $report.externalTargetPreserved = $true
} catch {
  $failure = $_.Exception.Message
} finally {
  if ($createdJunction -and (Test-Path -LiteralPath $junction)) {
    try { Remove-Item -LiteralPath $junction -Force } catch { $cleanupErrors += $_.Exception.Message }
  }
  if ($createdRoaming -and (Test-Path -LiteralPath $roamingRoot)) {
    try { Remove-Item -LiteralPath $roamingRoot -Recurse -Force } catch { $cleanupErrors += $_.Exception.Message }
  }
  if ($createdLocal -and (Test-Path -LiteralPath $localRoot)) {
    try { Remove-Item -LiteralPath $localRoot -Recurse -Force } catch { $cleanupErrors += $_.Exception.Message }
  }
  if ($createdExternal -and (Test-Path -LiteralPath $externalRoot)) {
    try { Remove-Item -LiteralPath $externalRoot -Recurse -Force } catch { $cleanupErrors += $_.Exception.Message }
  }
  if ($cleanupErrors.Count -eq 0 -and -not (Test-Path -LiteralPath $roamingRoot) -and -not (Test-Path -LiteralPath $localRoot) -and -not (Test-Path -LiteralPath $externalRoot)) {
    $report.cleanup = 'passed'
  } else {
    $report.cleanup = 'failed'
    $report.cleanupError = $cleanupErrors -join '; '
  }
}

if ($failure) { $report.error = $failure }
New-Item -ItemType Directory -Path (Split-Path -Parent $ReportPath) -Force | Out-Null
$report | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $ReportPath -Encoding utf8
if ($failure) { throw $failure }
if ($report.cleanup -ne 'passed') { throw 'Task 1.21 cleanup fixtures were not fully removed.' }
