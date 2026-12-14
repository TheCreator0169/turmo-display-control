# TURMO: registers or removes the elevated scheduled task "TURMO CpuTemp Helper" (the task of v3 kept its name, now running turmo-helper.exe).
# Run by the installer (already admin). Usage: helper_task.ps1 -Action install|remove|stop-app -Dir <folder>
#   install:  -Dir = folder with turmo-helper.exe
#   remove:   -Dir = same folder; also stops the v3 helpers of an older install by exact path (never by name)
#   stop-app: -Dir = install folder; stops the GUI and the Monitor started from it
param([Parameter(Mandatory)][ValidateSet('install','remove','stop-app')][string]$Action, [string]$Dir = '')
$ErrorActionPreference = 'Stop'
$task = 'TURMO CpuTemp Helper'
function Stop-ByPath([string[]]$Paths) {
  # Exact full path only, never the process name.
  Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -and ($Paths -contains $_.ExecutablePath) } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
}
function Stop-Helpers {
  # this install, then the v3 install that may hold port 18234 (exclusive bind)
  $v3 = Join-Path $env:ProgramFiles 'TURMO Display Control'
  Stop-ByPath @(
    (Join-Path $Dir 'turmo-helper.exe'),
    (Join-Path $v3 'TURMO-CpuTempHelper-rs\turmo-helper.exe'),
    (Join-Path $v3 'TURMO-CpuTempHelper\TURMO-CpuTempHelper.exe'))
}
try {
  if ($Action -eq 'stop-app') {
    $root = (Join-Path $Dir '*')
    $skip = Join-Path $Dir 'helper\*'
    Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -and $_.ExecutablePath -like $root -and $_.ExecutablePath -notlike $skip } |
      ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    Start-Sleep -Milliseconds 800   # let Windows release the file locks
  } elseif ($Action -eq 'install') {
    $exe = Join-Path $Dir 'turmo-helper.exe'
    if (-not (Test-Path -LiteralPath $exe)) { throw "helper not found: $exe" }
    # The XML is built from text: a name with & or < (a user name, a folder) must not break it.
    $esc = { param($t) [System.Security.SecurityElement]::Escape($t) }
    $user = & $esc "$env:USERDOMAIN\$env:USERNAME"
    $exeX = & $esc $exe
    $dirX = & $esc $Dir
    $xml = @"
<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>TURMO CPU temperature helper (elevated, localhost read-only)</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>$user</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>$user</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <RestartOnFailure><Interval>PT1M</Interval><Count>3</Count></RestartOnFailure>
    <StartWhenAvailable>true</StartWhenAvailable>
    <Enabled>true</Enabled>
    <Hidden>true</Hidden>
  </Settings>
  <Actions Context="Author"><Exec><Command>$exeX</Command><WorkingDirectory>$dirX</WorkingDirectory></Exec></Actions>
</Task>
"@
    # PrepareToInstall cannot do this on a first install (the script is not on disk yet): free the port before the new helper starts.
    Stop-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue
    Stop-Helpers
    Register-ScheduledTask -TaskName $task -Xml $xml -Force | Out-Null
    Start-ScheduledTask -TaskName $task
  } else {
    Stop-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue
    Unregister-ScheduledTask -TaskName $task -Confirm:$false -ErrorAction SilentlyContinue
    Stop-Helpers
  }
} catch {
  $_ | Out-File (Join-Path $env:TEMP 'turmo_installer_helper.log')
  exit 1
}
