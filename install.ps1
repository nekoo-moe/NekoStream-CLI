$ErrorActionPreference = 'Stop'

$repository = if ($env:NEKOSTREAM_REPOSITORY) { $env:NEKOSTREAM_REPOSITORY } else { 'nekoo-moe/NekoStream-CLI' }
$version = if ($env:NEKOSTREAM_VERSION) { $env:NEKOSTREAM_VERSION } else { 'latest' }
# Windows PowerShell 5.1 can resolve RuntimeInformation without OSArchitecture.
# W6432 reports the native OS when this script runs in a 32-bit process.
$architecture = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
if ($architecture -eq 'AMD64') {
    $target = 'win32-x64'
} else {
    throw "NekoStream does not publish a Rust CLI for Windows $architecture yet."
}
$asset = "nekostream-$target.zip"
$releaseBase = if ($env:NEKOSTREAM_RELEASE_BASE_URL) { $env:NEKOSTREAM_RELEASE_BASE_URL } else { "https://github.com/$repository/releases" }
$apiBase = if ($env:NEKOSTREAM_API_BASE_URL) { $env:NEKOSTREAM_API_BASE_URL } else { 'https://api.github.com' }

# Authenticated gh handles private release assets without exposing tokens in URLs.
$useGitHubCli = $false
if (-not $env:NEKOSTREAM_RELEASE_BASE_URL -and -not $env:NEKOSTREAM_API_BASE_URL -and (Get-Command gh -ErrorAction SilentlyContinue)) {
    & gh auth status --hostname github.com *> $null
    $useGitHubCli = $LASTEXITCODE -eq 0
}
if ($version -eq 'latest') {
    if ($useGitHubCli) {
        $version = & gh release view --repo "github.com/$repository" --json tagName --jq '.tagName'
        if ($LASTEXITCODE -ne 0) { throw 'Could not query the latest authenticated GitHub release.' }
        $version = "$version".Trim()
    } else {
        $release = Invoke-RestMethod -Uri "$apiBase/repos/$repository/releases/latest" -Headers @{ 'User-Agent' = 'NekoStream-CLI-Installer' }
        $version = $release.tag_name
    }
} elseif (-not $version.StartsWith('v')) {
    $version = "v$version"
}
if ($version -notmatch '^v[A-Za-z0-9._-]+$') {
    throw 'NEKOSTREAM_VERSION must be a release tag such as v2026.11.2.'
}

$tempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tempRoot | Out-Null
try {
    $downloadBase = "$releaseBase/download/$version"
    $archivePath = Join-Path $tempRoot $asset
    $checksumPath = "$archivePath.sha256"
    if ($useGitHubCli) {
        & gh release download $version --repo "github.com/$repository" --pattern $asset --pattern "$asset.sha256" --dir $tempRoot
        if ($LASTEXITCODE -ne 0) { throw "Could not download authenticated release $version. Run gh auth login and check repository access." }
    } else {
        Invoke-WebRequest -UseBasicParsing -Uri "$downloadBase/$asset" -OutFile $archivePath
        Invoke-WebRequest -UseBasicParsing -Uri "$downloadBase/$asset.sha256" -OutFile $checksumPath
    }

    $expected = ((Get-Content -LiteralPath $checksumPath -TotalCount 1) -split '\s+')[0].ToLowerInvariant()
    $actual = (Get-FileHash -LiteralPath $archivePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if (-not $expected -or $expected -ne $actual) {
        throw 'SHA-256 verification failed; the downloaded archive may be incomplete or altered.'
    }

    Expand-Archive -LiteralPath $archivePath -DestinationPath $tempRoot
    $packageDir = Join-Path $tempRoot "nekostream-$target"
    $executable = Join-Path $packageDir 'nekostream.exe'
    $player = Join-Path $packageDir 'player\nekostream-player.exe'
    if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) {
        throw 'The release archive does not contain the expected Rust executable.'
    }
    if (-not (Test-Path -LiteralPath $player -PathType Leaf)) {
        throw 'The release archive is missing the Rust player.'
    }

    foreach ($asset in @('nekostream-player.dll', 'nekostream-player.exe.manifest', 'player-bundle.json', 'libcef.dll', 'icudtl.dat', 'resources.pak', 'chrome_100_percent.pak', 'chrome_200_percent.pak', 'locales\en-US.pak')) {
        if (-not (Test-Path -LiteralPath (Join-Path $packageDir "player\$asset") -PathType Leaf)) {
            throw "The release archive is missing native player asset: $asset"
        }
    }

    $installRoot = if ($env:NEKOSTREAM_INSTALL_DIR) { $env:NEKOSTREAM_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\NekoStream' }
    $releasesRoot = Join-Path $installRoot 'releases'
    $releaseDir = Join-Path $releasesRoot $version
    $stageDir = Join-Path $releasesRoot ".$version.staging.$PID"
    $backupDir = Join-Path $releasesRoot ".$version.backup.$PID"
    $binDir = Join-Path $installRoot 'bin'
    New-Item -ItemType Directory -Path $releasesRoot, $binDir -Force | Out-Null
    if (Test-Path -LiteralPath $stageDir) { Remove-Item -LiteralPath $stageDir -Recurse -Force }
    if (Test-Path -LiteralPath $backupDir) { Remove-Item -LiteralPath $backupDir -Recurse -Force }
    Move-Item -LiteralPath $packageDir -Destination $stageDir
    if (Test-Path -LiteralPath $releaseDir) {
        Move-Item -LiteralPath $releaseDir -Destination $backupDir
    }
    try {
        Move-Item -LiteralPath $stageDir -Destination $releaseDir
    } catch {
        if (Test-Path -LiteralPath $backupDir) { Move-Item -LiteralPath $backupDir -Destination $releaseDir }
        throw
    }
    if (Test-Path -LiteralPath $backupDir) { Remove-Item -LiteralPath $backupDir -Recurse -Force }

    $launcher = Join-Path $binDir 'nekostream.cmd'
    if ((Test-Path -LiteralPath $launcher) -and -not ((Get-Content -LiteralPath $launcher -Raw) -match 'Managed by the NekoStream installer')) {
        throw "A different command already exists at $launcher. Remove it or change the install directory first."
    }
    $launcherTemp = Join-Path $binDir ".nekostream.$PID.cmd"
    $relativeRelease = "..\releases\$version"
    # Parse the exit with the invocation before an update replaces this running batch file.
    # CALL expands the exit code after the child returns, with delayed expansion still off.
    $launcherContent = "@echo off`r`nsetlocal DisableDelayedExpansion`r`nrem Managed by the NekoStream installer.`r`nset `"ERRORLEVEL=`"`r`nset `"NEKOSTREAM_INSTALL_DIR=%~dp0..`"`r`nset `"NEKOSTREAM_BIN_DIR=%~dp0`"`r`nif not defined NEKOSTREAM_PLAYER_DIR set `"NEKOSTREAM_PLAYER_DIR=%~dp0$relativeRelease\player`"`r`n(`r`n  `"%~dp0$relativeRelease\nekostream.exe`" %*`r`n  call exit /b %%errorlevel%%`r`n)`r`n"
    [System.IO.File]::WriteAllText($launcherTemp, $launcherContent, [System.Text.Encoding]::ASCII)
    Move-Item -LiteralPath $launcherTemp -Destination $launcher -Force

    # Run the selected bundle's maintenance, including migration of leftovers
    # from releases before automatic cleanup. Preserve the caller's overrides;
    # this diagnostic always selects the newly installed player explicitly.
    $savedInstallDir = $env:NEKOSTREAM_INSTALL_DIR
    $savedBinDir = $env:NEKOSTREAM_BIN_DIR
    $savedExitCode = $LASTEXITCODE
    try {
        $env:NEKOSTREAM_INSTALL_DIR = [System.IO.Path]::GetFullPath($installRoot)
        $env:NEKOSTREAM_BIN_DIR = [System.IO.Path]::GetFullPath($binDir)
        & (Join-Path $releaseDir 'nekostream.exe') --player-dir (Join-Path $releaseDir 'player') doctor --json *> $null
    } catch {
        # Locked files and unavailable diagnostics are retried on a later launch.
    } finally {
        $env:NEKOSTREAM_INSTALL_DIR = $savedInstallDir
        $env:NEKOSTREAM_BIN_DIR = $savedBinDir
        $LASTEXITCODE = $savedExitCode
    }

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $pathEntries = @($userPath -split ';' | Where-Object { $_ })
    if (-not ($pathEntries | Where-Object { $_.TrimEnd('\') -ieq $binDir.TrimEnd('\') })) {
        $newUserPath = if ($userPath) { "$userPath;$binDir" } else { $binDir }
        [Environment]::SetEnvironmentVariable('Path', $newUserPath, 'User')
    }
    if (-not (($env:Path -split ';') | Where-Object { $_ -and $_.TrimEnd('\') -ieq $binDir.TrimEnd('\') })) {
        $env:Path = "$binDir;$env:Path"
    }

    Write-Host "Installed NekoStream $version for $target."
    Write-Host "Global command: $launcher"
    Write-Host 'Try: nekostream --help'
    Write-Host 'The Rust CLI and native player are installed together. Try: nekostream doctor --json'
    Write-Host 'The PATH update applies to new terminals too; this session is ready now.'
} finally {
    Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
}
