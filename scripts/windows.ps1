$ErrorActionPreference = "Stop"
Set-Location "$PSScriptRoot\.."
$version = python scripts/version.py
if ($LASTEXITCODE) { throw "version lookup failed" }
$dist = New-Item -ItemType Directory -Force target/dist
$folder = New-Item -ItemType Directory -Force "target/Ieorok-$version"
Copy-Item target/release/ieorok.exe "$folder/Ieorok.exe"
$env:LOCALAPPDATA = Join-Path $env:RUNNER_TEMP "Ieorok-테스트-$version"
New-Item -ItemType Directory -Force $env:LOCALAPPDATA | Out-Null
$p = Start-Process "$folder/Ieorok.exe" -PassThru -RedirectStandardError "$folder/launch.log"
try {
    for ($i=0; $i -lt 60; $i++) {
        Start-Sleep -Milliseconds 500
        $p.Refresh()
        if ($p.HasExited) { Get-Content "$folder/launch.log"; throw "Launch failed $($p.ExitCode)" }
        if ($p.MainWindowHandle -ne 0 -and $p.Responding -and $p.MainWindowTitle.Contains($version)) { break }
    }
    if ($i -eq 60) { Get-Content "$folder/launch.log"; throw 'No responsive Ieorok window' }
    Write-Host "Started $($p.MainWindowTitle)"
    if (!(Test-Path "$env:LOCALAPPDATA\Ieorok\Ieorok.sqlite3")) { throw 'Missing Windows notebook database' }
    if (!$p.CloseMainWindow() -or !$p.WaitForExit(15000) -or $p.ExitCode -ne 0) { throw 'Clean shutdown failed' }
} finally {
    if (!$p.HasExited) { $p.Kill() }
}
$zip = "$dist/Ieorok-$version-Windows-x64.zip"
Compress-Archive -Path "$folder/Ieorok.exe" -DestinationPath $zip -Force
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $(Split-Path $zip -Leaf)" | Set-Content "$zip.sha256" -Encoding ascii
