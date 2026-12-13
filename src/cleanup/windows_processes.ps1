$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)

try {
    # The profile name contains the parent CLI's PID. A surviving browser can
    # still hold the profile after its parent exits, including a custom binary.
    $overrides = @(foreach ($image in @($env:NEKOSTREAM_CHROMIUM, $env:NEKOSTREAM_PLAYER_PATH)) {
        if ($image) { [IO.Path]::GetFileName($image.Replace('\', '/')) }
    })
    $app = '^(nekostream(-player)?|electron|chrome|chromium|msedge)(\.exe)?$'
    # Keep this in sync with windows_resource_arguments in cleanup.rs.
    $resources = '--(user-data|profile|cef|player|data)-dir|player-main\.js'
    $all = @(Get-CimInstance Win32_Process -Property ProcessId,Name,ExecutablePath,CommandLine)
    if ($all.Count -eq 0) { throw 'Windows process inventory unavailable' }
    $visible = @(foreach ($p in $all) {
        # This PowerShell process includes the script itself on its command line.
        if ($p.ProcessId -eq $PID) { continue }
        $hasResources = $p.CommandLine -match $resources
        $managed = $p.Name -match $app -or $p.Name -in $overrides
        if (($managed -or $hasResources) -and (-not $p.ExecutablePath -or -not $p.CommandLine)) {
            # An app can exit between the CIM query and this check.
            if (-not (Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue)) { continue }
            throw "Process inspection unavailable: $($p.Name) [$($p.ProcessId)]"
        }
        # All PIDs protect live profile owners. Retain every readable image
        # path for release protection, but only forward resource-bearing args.
        if ($p.ExecutablePath) {
            [pscustomobject]@{
                ProcessId = $p.ProcessId
                Name = $p.Name
                ExecutablePath = $p.ExecutablePath
                CommandLine = if ($hasResources) { $p.CommandLine } else { '' }
            }
        }
    })
    @{pids=@($all.ProcessId); processes=$visible} | ConvertTo-Json -Depth 4 -Compress
} catch {
    @{inspectionError=$_.Exception.Message} | ConvertTo-Json -Compress
}
