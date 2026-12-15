# Run on the Windows packaging runner, after xtask check-package.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$out = Join-Path $root 'release'
$bundle = Join-Path $out 'nekostream-desktop-win32-x64'
$version = (Get-Content "$root/desktop/Cargo.toml" | Select-String '^version = "(\d+\.\d+\.\d+)"$').Matches.Groups[1].Value
if (!$version) { throw 'Missing Desktop version' }
$compiler = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Inno Setup 6\ISCC.exe'
if (!(Test-Path $compiler) -and $env:GITHUB_ACTIONS -eq 'true') {
    choco install innosetup --no-progress -y
    if ($LASTEXITCODE) { throw 'Inno Setup installation failed' }
}
$icon = Get-ChildItem "$root/target/release" -Recurse -Filter nekostream.ico -File | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (!$icon) { throw 'Missing application icon' }
& $compiler /Qp "/DAppVersion=$version" "/DIconPath=$($icon.FullName)" "/DBundlePath=$bundle" "/DOutputPath=$out" "$PSScriptRoot/windows.iss"
if ($LASTEXITCODE) { throw 'Inno Setup compilation failed' }
$installer = Join-Path $out 'nekostream-desktop-win32-x64-setup.exe'
if ($env:GITHUB_ACTIONS -eq 'true') {
    $testRoot = Join-Path $env:RUNNER_TEMP "NekoStream Smoke $([guid]::NewGuid())"
    $argsSetup = @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',"/DIR=""$testRoot""")
    $setup = Start-Process -FilePath $installer -ArgumentList $argsSetup -PassThru -Wait -WindowStyle Hidden
    if ($setup.ExitCode) { throw "Setup failed: $($setup.ExitCode)" }
    $check = Start-Process -FilePath "$testRoot/nekostream-desktop.exe" -ArgumentList "--verify-desktop-bundle","desktop-v$version" -PassThru -Wait -WindowStyle Hidden
    if ($check.ExitCode) { throw 'Installed Desktop or CEF verification failed' }
    $uninstall = Start-Process -FilePath "$testRoot/unins000.exe" -ArgumentList '/VERYSILENT','/NORESTART' -Wait -PassThru -WindowStyle Hidden
    if ($uninstall.ExitCode -or (Test-Path "$testRoot/nekostream-desktop.exe")) { throw 'Uninstall failed' }
}
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $installer).Hash.ToLowerInvariant()
"$hash  $(Split-Path $installer -Leaf)" | Set-Content -Encoding ascii "$installer.sha256"
