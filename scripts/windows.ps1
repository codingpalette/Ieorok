$ErrorActionPreference = "Stop"
Set-Location "$PSScriptRoot\.."
$version = python scripts/version.py
if ($LASTEXITCODE) { throw "version lookup failed" }
$fileVersion = (Get-Item target/release/ieorok.exe).VersionInfo.ProductVersion
if ($fileVersion -ne $version) { throw "Wrong Windows resource version ($fileVersion)" }
$dist = New-Item -ItemType Directory -Force target/dist
$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if (!(Test-Path $iscc)) { $iscc = (Get-Command ISCC.exe -ErrorAction Stop).Source }
& $iscc "/DAppVersion=$version" scripts/windows.iss
if ($LASTEXITCODE) { throw "Installer build failed" }
$installer = Join-Path $dist.FullName "Ieorok-$version-Windows-x64-Setup.exe"
if (!$env:RUNNER_TEMP) { throw "Installation test requires an isolated Windows runner" }
$folder = Join-Path $env:RUNNER_TEMP "Ieorok-설치 테스트"
function Install-IeorokFixture {
    $result = Start-Process $installer -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=""$folder""" -Wait -PassThru
    if ($result.ExitCode -ne 0) { throw "Setup failed: $($result.ExitCode)" }
    if ((Get-FileHash "$folder/Ieorok.exe").Hash -ne (Get-FileHash target/release/ieorok.exe).Hash) { throw "Wrong installed executable" }
}
Install-IeorokFixture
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

$db = "$env:LOCALAPPDATA\Ieorok\Ieorok.sqlite3"
$before = (Get-FileHash $db).Hash
Install-IeorokFixture
if ((Get-FileHash $db).Hash -ne $before) { throw "Notes changed during reinstall" }
$remove = Start-Process "$folder/unins000.exe" -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART" -Wait -PassThru
if ($remove.ExitCode -ne 0 -or (Test-Path "$folder/Ieorok.exe")) { throw "Uninstall failed" }
if ((Get-FileHash $db).Hash -ne $before) { throw "Notes changed during uninstall" }
$hash = (Get-FileHash $installer -Algorithm SHA256).Hash.ToLowerInvariant()
# macOS shasum treats the CR in a Windows line ending as part of the filename.
"$hash  $(Split-Path $installer -Leaf)`n" | Set-Content "$installer.sha256" -Encoding ascii -NoNewline
