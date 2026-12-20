[CmdletBinding()]
param(
    [ValidateRange(1,65535)][int]$Port = 3110,
    [string]$DriveHome = (Join-Path $PSScriptRoot '.local\chonkster'),
    [switch]$BrowserOnly,
    [switch]$NoBuild
)
$ErrorActionPreference = 'Stop'
$previousPort = $env:SHOJI_PORT
$previousHome = $env:THUMBOS_HOME
$previousPython = $env:PYTHONUTF8
$previousTarget = $env:CARGO_TARGET_DIR
if (!$env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = 'target/desktop' }
$sim = $null
$env:SHOJI_PORT = "$Port"
$env:THUMBOS_HOME = [IO.Path]::GetFullPath($DriveHome)
$env:PYTHONUTF8 = '1'
Push-Location $PSScriptRoot
$session = Join-Path $PSScriptRoot ('.local\shoji.' + [guid]::NewGuid().ToString('N'))
$uiPath = Join-Path $session 'shoji-server.exe'
$simPath = Join-Path $session 'thumbos-sim.exe'
try {
    New-Item -ItemType Directory -Path $session -Force | Out-Null
    $url = "http://127.0.0.1:$Port/"
    $existing = $null
    try { $existing = (Invoke-WebRequest -Uri $url -UseBasicParsing -TimeoutSec 1).Content } catch {}
    if ($existing) {
        if ($existing -notmatch 'Shoji Web' -or $existing -match 'data-device="p4"') {
            throw "Port $Port belongs to another service. Choose a different -Port."
        }
        Write-Host "Reusing the running simulator at $url (existing drive and lifetime)."
        if ($BrowserOnly) { return }
        if (!$NoBuild) {
            cargo build --locked --bin shoji-server
            if ($LASTEXITCODE -ne 0) { throw 'Shoji Classic build failed.' }
        }
        Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'debug\shoji-server.exe') -Destination $uiPath
        Start-Process -FilePath $uiPath -Wait
        return
    }
    $programs = @('--bin','thumbos-sim')
    if ($BrowserOnly) {
        $programs += '--no-default-features'
    } else {
        $programs += @('--bin','shoji-server')
    }
    if (!$NoBuild) {
        cargo build --locked @programs
        if ($LASTEXITCODE -ne 0) { throw 'thumbOS build failed.' }
    }
    Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'debug\thumbos-sim.exe') -Destination $simPath
    Write-Host "Chonkster SSD   $env:THUMBOS_HOME"
    Write-Host "Shoji Web       $url"
    if ($BrowserOnly) {
        Write-Host 'Open the URL above. Press Ctrl+C here to stop the simulator.'
        & $simPath
        if ($LASTEXITCODE -ne 0) { throw 'Simulator stopped with an error.' }
    } else {
        $sim = Start-Process -FilePath $simPath -WindowStyle Hidden -PassThru
        $ready = $false
        for ($i = 0; $i -lt 40; $i++) {
            Start-Sleep -Milliseconds 125
            if ($sim.HasExited) { throw "Cannot start simulator. Check the drive directory and port $Port." }
            try {
                $result = Invoke-WebRequest -Uri $url -UseBasicParsing -TimeoutSec 1
                if ($result.Content -match 'Shoji Web') { $ready = $true; break }
            } catch { continue }
        }
        if (!$ready) { throw 'Simulator did not become ready.' }
        Write-Host 'Closing Shoji Classic also stops this simulator.'
        Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'debug\shoji-server.exe') -Destination $uiPath
        $app = Start-Process -FilePath $uiPath -PassThru -Wait
        if ($app.ExitCode -ne 0) { throw "Shoji Classic exited with code $($app.ExitCode)." }
    }
} finally {
    if ($sim -and !$sim.HasExited) { $sim.Kill(); $sim.WaitForExit() }
    $env:SHOJI_PORT = $previousPort
    $env:THUMBOS_HOME = $previousHome
    $env:PYTHONUTF8 = $previousPython
    $env:CARGO_TARGET_DIR = $previousTarget
    Remove-Item -LiteralPath $simPath,$uiPath -ErrorAction SilentlyContinue
    if ((Test-Path -LiteralPath $session) -and !(Get-ChildItem -LiteralPath $session -Force)) {
        Remove-Item -LiteralPath $session
    }
    Pop-Location
}
