$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$env:PYTHONUTF8 = '1'
$network = Get-NetConnectionProfile -InterfaceAlias 'Wi-Fi' -ErrorAction SilentlyContinue
if (!$network -or $network.NetworkCategory -ne 'Private') {
    throw 'Install while connected to the private household Wi-Fi.'
}
$ip = Get-NetIPAddress -AddressFamily IPv4 -InterfaceIndex $network.InterfaceIndex |
    Where-Object AddressState -eq 'Preferred' | Select-Object -First 1 -ExpandProperty IPAddress
if (!$ip -or !($ip -match '^(192\.168\.|10\.|172\.(1[6-9]|2[0-9]|3[01])\.)')) { throw 'No private IPv4 address' }
$sid=[System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
foreach ($folder in '.local','certs') {
    if (!(Test-Path -LiteralPath $folder)) { New-Item -Path $folder -ItemType Directory | Out-Null }
    & icacls.exe $folder /inheritance:r /grant:r "*$($sid):(OI)(CI)F" '*S-1-5-18:(OI)(CI)F' | Out-Null
    if ($LASTEXITCODE) { throw 'Cannot protect local files' }
}
# Retain the selected private network. Never bind every interface or the VPN.
if (!(Test-Path .local/network.json)) {
    @{network=$network.Name; alias=$network.InterfaceAlias; address=$ip} | ConvertTo-Json |
      Set-Content -Encoding utf8NoBOM .local/network.json
}
if (!(Test-Path .local/mac)) {
    (Get-NetAdapter -Name $network.InterfaceAlias).MacAddress.Replace('-',':').ToLowerInvariant() |
        Set-Content -Encoding ascii .local/mac
}
foreach ($name in 'owner','tsuku','sre','housemetrics','neonleaf','home-mail') {
    $file = ".local/$name.token"
    if (!(Test-Path -LiteralPath $file)) {
        [Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32)).ToLowerInvariant() |
          Set-Content -Encoding ascii $file
    }
}
$env:MINIFRAMEWORK_CERT_NAMES='kotodama.localhost'
$env:MINIFRAMEWORK_CERT_IPS=$ip
& 'C:/Program Files/Git/bin/bash.exe' ../../miniframework/tools/certs.sh . kotodama
if ($LASTEXITCODE) {throw 'Certificate generation failed'}
