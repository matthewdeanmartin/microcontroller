param([ValidateSet('install','start','stop','status','remove')] [string]$Action='status')
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$name='Kotodama'
$user=[System.Security.Principal.WindowsIdentity]::GetCurrent().Name
$program=(Get-Command pwsh.exe).Source
$arguments='-NoProfile -NonInteractive -WindowStyle Hidden -File "' + $PSScriptRoot + '\start.ps1"'
$prev=Get-ScheduledTask -TaskName $name -ErrorAction SilentlyContinue
if ($prev -and ($prev.Actions.Execute -ne $program -or $prev.Actions.Arguments -ne $arguments)) {
    throw 'An unrelated task already uses the name Kotodama.'
}
if ($Action -eq 'install') {
    if (!(Test-Path target/release/kotodama.exe)) {throw 'Build Kotodama first.'}
    if (!(Test-Path .local/owner.token)) {throw 'Run setup first.'}
}
if ($Action -in 'stop','remove','install') {
    if ($prev) { Stop-ScheduledTask -TaskName $name }
    $exe=Join-Path $PSScriptRoot '.local\kotodama.exe'
    Get-Process -Name kotodama -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $exe} |
        Stop-Process -Force
}
if ($Action -eq 'remove') {
    if ($prev) { Unregister-ScheduledTask -TaskName $name -Confirm:$false }
    return
}
if ($Action -eq 'install') {
    for ($attempt=0; $attempt -lt 20; $attempt++) {
        try {
            Copy-Item -LiteralPath target/release/kotodama.exe -Destination .local/kotodama.exe -Force
            break
        } catch [System.IO.IOException] {
            if ($attempt -eq 19) { throw }
            Start-Sleep -Milliseconds 400
        }
    }
    $launch=New-ScheduledTaskAction -Execute $program -Argument $arguments -WorkingDirectory $PSScriptRoot
    $trigger=New-ScheduledTaskTrigger -AtLogOn -User $user
    $owner=New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
    $settings=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -MultipleInstances IgnoreNew -StartWhenAvailable -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1)
    Register-ScheduledTask -TaskName $name -Description 'Kotodama household speech on the signed-in Windows desktop' -Action $launch -Trigger $trigger -Principal $owner -Settings $settings -Force | Out-Null
}
if ($Action -in 'install','start') { Start-ScheduledTask -TaskName $name }
Get-ScheduledTask -TaskName $name | Select-Object TaskName,State
