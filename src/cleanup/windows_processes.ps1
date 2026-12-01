$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)

function Test-DefenderSessionHelper($Process) {
    if ($Process.Name -ne 'DefenderSessionHelper.exe') { return $false }
    # PPL processes deny CIM command-line/owner queries. Limited-information
    # access still lets us verify the actual running image, not just its name.
    if (-not ('NekoStream.CleanupProcessImage' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
namespace NekoStream {
    public static class CleanupProcessImage {
        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool QueryFullProcessImageName(IntPtr process, uint flags, StringBuilder name, ref uint size);
        [DllImport("kernel32.dll")]
        private static extern bool CloseHandle(IntPtr handle);
        public static string Get(uint pid) {
            IntPtr handle = OpenProcess(0x1000, false, pid);
            if (handle == IntPtr.Zero) return null;
            try {
                uint size = 32768;
                StringBuilder name = new StringBuilder((int)size);
                return QueryFullProcessImageName(handle, 0, name, ref size) ? name.ToString() : null;
            } finally { CloseHandle(handle); }
        }
    }
}
'@
    }
    $image = [NekoStream.CleanupProcessImage]::Get($Process.ProcessId)
    if (-not $image -or [IO.Path]::GetFileName($image) -ne 'DefenderSessionHelper.exe') {
        throw 'Cannot verify the running DefenderSessionHelper.exe image'
    }
    $signature = Get-AuthenticodeSignature -LiteralPath $image
    $verified = ($signature.Status -eq 'Valid' -and $signature.SignerCertificate -and
        $signature.SignerCertificate.GetNameInfo([System.Security.Cryptography.X509Certificates.X509NameType]::SimpleName, $false) -in
        @('Microsoft Windows Publisher', 'Microsoft Windows', 'Microsoft Corporation'))
    if (-not $verified) { throw "Cannot verify DefenderSessionHelper.exe Microsoft signature: $($signature.Status)" }
    return $true
}

try {
$sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$all = @(Get-CimInstance Win32_Process)
$visible = @(foreach ($p in $all) {
    if ($p.ExecutablePath -and $p.CommandLine) {
        $p | Select-Object ProcessId,Name,ExecutablePath,CommandLine
    } elseif ($p.ProcessId -gt 4) {
        # Processes can disappear between enumeration and owner lookup.
        if (-not (Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue)) { continue }
        if ($p.Name -match '^(nekostream(-player)?|electron|chrome|chromium|msedge)(\.exe)?$') {
            throw "Process inspection unavailable: $($p.Name) [$($p.ProcessId)]"
        }
        $owner = Invoke-CimMethod -InputObject $p -MethodName GetOwnerSid -ErrorAction SilentlyContinue
        if ($owner -and $owner.ReturnValue -eq 0 -and $owner.Sid -ne $sid) { continue }
        # Session-zero Windows processes are protected from non-admin callers.
        # Only these fixed OS identities can be ignored without an owner; an
        # unknown or application process always defers this cleanup pass.
        $unknownOwner = -not $owner -or $owner.ReturnValue -ne 0
        if (Test-DefenderSessionHelper $p) { continue }
        if ($unknownOwner -and ($p.Name -eq 'csrss.exe' -or ($p.SessionId -eq 0 -and
            $p.Name -match '^(smss|wininit|services|lsass|lsm|svchost|fontdrvhost)\.exe$|^(Registry|Memory Compression|Secure System)$'))) { continue }
        if ($unknownOwner -or $owner.Sid -eq $sid) {
            throw "Process inspection unavailable: $($p.Name) [$($p.ProcessId)]"
        }
    }
})
@{pids=@($all | ForEach-Object {$_.ProcessId}); processes=$visible} |
    ConvertTo-Json -Depth 4 -Compress
} catch {
    @{inspectionError=$_.Exception.Message} | ConvertTo-Json -Compress
}
