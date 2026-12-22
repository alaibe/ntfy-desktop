# Installs the app with its setup, asks it its version, starts it, and removes it again (release.yml).
#   scripts/check-setup.ps1 <setup.exe> <version>
param([string]$Setup, [string]$Version)
$ErrorActionPreference = 'Stop'

function Run([string]$File, [string[]]$Arguments) {
    # Both are windowed programs, which PowerShell doesn't wait for by itself. Without --quiet they say what went wrong.
    $errors = Join-Path $env:RUNNER_TEMP 'ntfy-desktop-setup.log'
    $process = Start-Process -FilePath $File -ArgumentList $Arguments -PassThru -Wait -RedirectStandardError $errors
    Get-Content $errors
    if ($process.ExitCode -ne 0) { throw "$File $Arguments ended with $($process.ExitCode)" }
}

$root = Join-Path $env:LOCALAPPDATA 'Programs\ntfy desktop'
$app = Join-Path $root 'ntfy-desktop.exe'
$data = Join-Path $env:APPDATA 'cc.laibe.ntfy-desktop'
foreach ($there in $root, $data) { if (Test-Path $there) { throw "$there is there already" } }

# The runner's system account has no Start menu, which setup puts a shortcut in.
New-Item -ItemType Directory -Force (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs') | Out-Null

try {
    Run (Resolve-Path $Setup).Path @('--no-launch')
    Get-ChildItem $root | Format-Table Name, Length
    $receipt = Get-Content (Join-Path $root 'install.json') -Raw
    $receipt
    $receipt = $receipt | ConvertFrom-Json
    if ($receipt.app -ne 'ntfy-desktop' -or $receipt.artifact -ne 'desktop') { throw 'the receipt is not the one updates look for' }

    $info = (Get-Item $app).VersionInfo
    if ($info.ProductName -ne 'ntfy desktop' -or -not $info.FileVersion.StartsWith($Version)) { throw "the app says it is $($info.ProductName) $($info.FileVersion)" }
    $said = (& $app --version | Out-String).Trim()
    if ($said -ne "ntfy-desktop $Version (stable)") { throw "--version says '$said'" }

    # Its own folder and not NTFY_DESKTOP_DATA's, which turns updates off. Stats and error reports are off here.
    New-Item -ItemType Directory $data | Out-Null
    foreach ($name in 'usage.json', 'error-reports.json') {
        Set-Content -Encoding ascii -NoNewline (Join-Path $data $name) '{"off":true}'
    }
    $log = Join-Path $env:RUNNER_TEMP 'ntfy-desktop-check.log'
    $running = Start-Process -FilePath $app -PassThru -RedirectStandardError $log
    Start-Sleep -Seconds 15
    $running.Refresh()
    $ended = $running.HasExited
    if (-not $ended) { Stop-Process -Id $running.Id; $running.WaitForExit() }
    Get-Content $log
    Get-ChildItem -Recurse $data | Format-Table FullName, Length
    if ($ended) { throw "the app ended by itself with $($running.ExitCode)" }
    if (Select-String -Path $log -Pattern 'updater: off' -Quiet) { throw 'the app would not update itself' }

    Run $app @('--uninstall', '--purge')
    # The uninstaller finishes from a copy of itself, once this one has ended.
    for ($i = 0; $i -lt 30 -and ((Test-Path $app) -or (Test-Path $data)); $i++) { Start-Sleep -Seconds 1 }
    foreach ($left in $app, $data) { if (Test-Path $left) { throw "$left is still there" } }
    Write-Output 'Setup installs, starts and removes the app.'
} finally {
    # Or a failed check would stop the next one.
    Remove-Item -Recurse -Force $root, $data -ErrorAction SilentlyContinue
}
