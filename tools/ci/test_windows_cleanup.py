"""Exercise the shipped PowerShell inspection policy with isolated process data."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import unittest


POWERSHELL = shutil.which("pwsh") or shutil.which("powershell.exe")
SCRIPT = Path(__file__).resolve().parents[2] / "src/cleanup/windows_processes.ps1"
# Keep fixtures outside the PID range of the PowerShell test process on CI.
PID_BASE = 9_000_000


def process(name, pid=123, image=None, command=None):
    return dict(Name=name, ProcessId=PID_BASE + pid, ExecutablePath=image, CommandLine=command)


@unittest.skipUnless(POWERSHELL, "PowerShell is required for Windows cleanup policy tests")
class WindowsCleanupTests(unittest.TestCase):
    def inspect(self, *rows, override=None, exited=False):
        setup = r'''
function Get-CimInstance($ClassName, $Property) {
    if ($ClassName -ne 'Win32_Process' -or ($Property -join ',') -ne 'ProcessId,Name,ExecutablePath,CommandLine') {
        throw 'Unexpected query'
    }
    $case.rows
}
function Get-Process { if (-not $case.exited) { [pscustomobject]@{Id=123} } }
function Invoke-CimMethod { throw 'Unexpected per-process query' }
function Get-AuthenticodeSignature { throw 'Unexpected signature query' }
'''
        case = json.dumps(dict(rows=rows, exited=exited)).replace("'", "''")
        setup += "\n$case = '" + case + "' | ConvertFrom-Json\n"
        env = os.environ.copy()
        env.pop("NEKOSTREAM_PLAYER_PATH", None)
        env.pop("NEKOSTREAM_CHROMIUM", None)
        if override:
            env.update(override)
        result = subprocess.run(
            [POWERSHELL, "-NoProfile", "-NonInteractive", "-Command", setup + SCRIPT.read_text()],
            env=env, capture_output=True, encoding="utf-8", timeout=30, check=True,
        )
        self.assertEqual(result.stderr, "")
        return json.loads(result.stdout)

    def test_services_keep_owner_pids_without_blocking_or_disclosing_arguments(self):
        result = self.inspect(
            process("winlogon.exe", 1), process("DefenderSessionHelper.exe", 2),
            process("RAVBg64.exe", 3), process("unknown.exe", 4),
            process("another.exe", 5, r"C:\release\another.exe", "another --opaque private-value"),
            process("chrome.exe", 6, r"C:\chrome.exe", r"chrome --user-data-dir=C:\live-profile"),
        )
        self.assertEqual(result["pids"], list(range(PID_BASE + 1, PID_BASE + 7)))
        self.assertEqual([p["ProcessId"] for p in result["processes"]], [PID_BASE + 5, PID_BASE + 6])
        self.assertEqual(result["processes"][0]["ExecutablePath"], r"C:\release\another.exe")
        self.assertNotIn("private-value", json.dumps(result))
        self.assertIn(r"--user-data-dir=C:\live-profile", result["processes"][1]["CommandLine"])

    def test_unreadable_app_browser_and_overrides_defer_cleanup(self):
        for name in ("nekostream.exe", "nekostream-player.exe", "electron.exe", "chrome.exe",
                     "chromium.exe", "msedge.exe", "CUSTOM.exe", "custom-player.exe"):
            with self.subTest(name=name):
                result = self.inspect(process(name, image="C:/Apps/" + name), override={
                    "NEKOSTREAM_CHROMIUM": r"C:\Apps\custom.exe",
                    "NEKOSTREAM_PLAYER_PATH": "C:/Apps/custom-player.exe",
                })
                self.assertIn("inspectionError", result)

    def test_resource_flags_and_legacy_positional_paths_survive_unknown_executable_names(self):
        commands = [f'helper --{flag}-dir="C:/live profile"' for flag in
                    ("user-data", "profile", "cef", "player", "data")]
        commands.append('helper "C:/old release/player/player-main.js"')
        rows = [process("helper.exe", i, "C:/helper.exe", cmd) for i, cmd in enumerate(commands, 1)]
        result = self.inspect(*rows)
        self.assertEqual([p["CommandLine"] for p in result["processes"]], commands)

    def test_incomplete_resource_user_defers_cleanup_until_exit(self):
        row = process("helper.exe", command="helper --profile-dir=C:/profile private-value")
        result = self.inspect(row)
        self.assertIn("inspectionError", result)
        self.assertNotIn("private-value", json.dumps(result))
        self.assertEqual(self.inspect(row, exited=True), {"pids": [row["ProcessId"]], "processes": []})

    def test_empty_inventory_cannot_authorize_deletion(self):
        self.assertIn("inspectionError", self.inspect())


if __name__ == "__main__":
    unittest.main()
