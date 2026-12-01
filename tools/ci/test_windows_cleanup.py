"""Exercise the shipped PowerShell inspection policy with isolated process data."""

import json
from pathlib import Path
import shutil
import subprocess
import unittest


POWERSHELL = shutil.which("pwsh") or shutil.which("powershell.exe")
SCRIPT = Path(__file__).resolve().parents[2] / "src/cleanup/windows_processes.ps1"


@unittest.skipUnless(POWERSHELL, "PowerShell is required for Windows cleanup policy tests")
class WindowsCleanupTests(unittest.TestCase):
    def test_native_image_query_compiles(self):
        source = SCRIPT.read_text().split("@'\n", 1)[1].split("\n'@", 1)[0]
        result = subprocess.run(
            [POWERSHELL, "-NoProfile", "-NonInteractive", "-Command",
             "Add-Type -TypeDefinition @'\n" + source + "\n'@"],
            capture_output=True, text=True, timeout=30, check=True,
        )
        self.assertEqual(result.stderr, "")

    def inspect(self, *, name="DefenderSessionHelper.exe", image=None,
                status="Valid", signer="Microsoft Windows Publisher", owner=2,
                owner_sid="current-user"):
        setup = r'''
Add-Type -TypeDefinition @'
namespace NekoStream {
    public static class CleanupProcessImage {
        public static string Get(uint pid) {
            return System.Environment.GetEnvironmentVariable("CLEANUP_TEST_IMAGE");
        }
    }
}
'@
function Get-CimInstance {
    [pscustomobject]@{ProcessId=123; Name=$case.name; SessionId=1; ExecutablePath=$null; CommandLine=$null}
    [pscustomobject]@{ProcessId=456; Name='chrome.exe'; SessionId=1; ExecutablePath='C:\chrome.exe'; CommandLine='chrome --user-data-dir=C:\live-profile'}
}
function Get-Process { return [pscustomobject]@{Id=123} }
function Invoke-CimMethod { return [pscustomobject]@{ReturnValue=$case.owner; Sid=$case.owner_sid} }
function Get-AuthenticodeSignature {
    $certificate = [pscustomobject]@{Signer=$case.signer}
    $certificate | Add-Member ScriptMethod GetNameInfo { param($kind, $issuer) return $this.Signer }
    return [pscustomobject]@{Status=$case.status; SignerCertificate=$certificate}
}
'''
        case = dict(name=name, status=status, signer=signer, owner=owner,
                    owner_sid=owner_sid)
        setup += "\n$case = '" + json.dumps(case) + "' | ConvertFrom-Json\n"
        image = image if image is not None else "C:/Defender/DefenderSessionHelper.exe"
        setup += "$env:CLEANUP_TEST_IMAGE = '" + image + "'\n"
        # Replace only the Windows identity lookup; the production policy and
        # JSON serialization run unchanged on Linux and Windows alike.
        script = SCRIPT.read_text().replace(
            "[System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value",
            "'current-user'",
        )
        result = subprocess.run(
            [POWERSHELL, "-NoProfile", "-NonInteractive", "-Command", setup + script],
            capture_output=True, text=True, timeout=30, check=True,
        )
        self.assertEqual(result.stderr, "")
        return json.loads(result.stdout)

    def test_verified_defender_does_not_disable_cleanup_or_hide_live_profiles(self):
        for owner in [0, 2]:
            with self.subTest(owner=owner):
                result = self.inspect(owner=owner)
                self.assertEqual(result["pids"], [123, 456])
                self.assertEqual(len(result["processes"]), 1)
                self.assertIn("--user-data-dir=C:\\live-profile", result["processes"][0]["CommandLine"])

    def test_untrusted_or_unverifiable_defender_defers_cleanup(self):
        for case in [
            {"status": "NotSigned"},
            {"status": "HashMismatch"},
            {"signer": "Untrusted Publisher"},
            {"image": ""},
            {"image": "C:/Other/application.exe"},
        ]:
            with self.subTest(case=case):
                self.assertIn("inspectionError", self.inspect(**case))

    def test_unknown_and_application_processes_still_defer_cleanup(self):
        for name in ["unknown.exe", "nekostream.exe", "nekostream-player.exe", "electron.exe", "chrome.exe"]:
            with self.subTest(name=name):
                self.assertIn("inspectionError", self.inspect(name=name))

    def test_current_user_process_with_unreadable_arguments_still_defers_cleanup(self):
        self.assertIn("inspectionError", self.inspect(owner=0, name="unknown.exe"))

    def test_other_users_processes_remain_in_pid_inventory(self):
        result = self.inspect(name="other-user.exe", owner=0, owner_sid="other-user")
        self.assertEqual(result["pids"], [123, 456])
        self.assertNotIn("inspectionError", result)


if __name__ == "__main__":
    unittest.main()
