# Run from an elevated PowerShell under the same account used for setup.
param([switch]$Quitar)
$ErrorActionPreference = 'Stop'
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$name = "SurcoBeta-$($identity.User.Value)"
if ($Quitar) {
    Unregister-ScheduledTask -TaskName $name -Confirm:$false
    exit
}
$exe = Join-Path $PSScriptRoot 'runtime\python.exe'
$ctl = Join-Path $PSScriptRoot 'server\win_server.py'
if (!(Test-Path "$env:LOCALAPPDATA\SurcoBeta\servidor\profile.json")) {
    throw 'Ejecuta primero servidor.cmd setup con esta cuenta.'
}
$action = New-ScheduledTaskAction -Execute $exe -Argument ('-I -X utf8 "'+$ctl+'" boot') -WorkingDirectory $PSScriptRoot
$principal = New-ScheduledTaskPrincipal -UserId $identity.Name -LogonType S4U -RunLevel Limited
$trigger = New-ScheduledTaskTrigger -AtStartup
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -StartWhenAvailable -RestartCount 5 -RestartInterval (New-TimeSpan -Minutes 1) -MultipleInstances IgnoreNew
Register-ScheduledTask -TaskName $name -Action $action -Principal $principal -Trigger $trigger -Settings $settings -Force
