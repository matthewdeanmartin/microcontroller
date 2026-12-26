$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$profileFile = Get-Content -LiteralPath .local/network.json -Raw | ConvertFrom-Json
Remove-Item Env:KOTODAMA_LAN -ErrorAction SilentlyContinue
# Set "proxy": true in network.json when ../traefik owns port 443 on the LAN.
Remove-Item Env:KOTODAMA_PROXIED -ErrorAction SilentlyContinue
if ($profileFile.proxy) { $env:KOTODAMA_PROXIED = '1' }
# A change of network restarts the process and invalidates any UI sessions.
function Get-KotodamaAddress {
    $conn = Get-NetConnectionProfile -InterfaceAlias $profileFile.alias -ErrorAction SilentlyContinue
    if ($conn -and $conn.Name -eq $profileFile.network -and $conn.NetworkCategory -eq 'Private') {
        return Get-NetIPAddress -AddressFamily IPv4 -InterfaceIndex $conn.InterfaceIndex -ErrorAction SilentlyContinue |
            Where-Object AddressState -eq 'Preferred' | Select-Object -First 1 -ExpandProperty IPAddress
    }
}
$exe = (Resolve-Path .local/kotodama.exe).Path
while ($true) {
    $env:KOTODAMA_LAN = Get-KotodamaAddress
    $process = Start-Process -FilePath $exe -WorkingDirectory $PSScriptRoot -WindowStyle Hidden -PassThru -RedirectStandardError "$PSScriptRoot/.local/service.log"
    while (!$process.WaitForExit(20000)) {
        if ([string](Get-KotodamaAddress) -ne [string]$env:KOTODAMA_LAN) {
            $process.Kill()
            $process.WaitForExit()
            break
        }
    }
    if ($process.ExitCode -eq 1) {exit 1}
    Start-Sleep -Seconds 2
}
