#!/usr/bin/env python3
"""Exercise two genuine native release packages outside the build checkout.

Only fixed fixture data enters this harness. Reports omit paths, URLs, command
output and environment values; failure details remain in the private job log.
"""
import argparse
import hashlib
import http.server
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import threading


def digest(path):
    value = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            value.update(chunk)
    return value.hexdigest()


def version(value):
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", value):
        raise ValueError("acceptance requires real stable three-part versions")
    return tuple(map(int, value.split(".")))


def package(directory, target):
    metadata = json.loads((directory / "acceptance-build.json").read_text())
    if metadata["target"] != target:
        raise ValueError("artifact target mismatch")
    version(metadata["version"])
    extension = "zip" if target == "win32-x64" else "tar.gz"
    archive = directory / f"nekostream-{target}.{extension}"
    expected = Path(str(archive) + ".sha256").read_text().split()[0]
    actual = digest(archive)
    if expected.lower() != actual:
        raise ValueError("artifact SHA-256 mismatch")
    return metadata, archive, actual


def run(command, cwd, env, success=True):
    result = subprocess.run(command, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                            capture_output=True, text=True, encoding="utf-8",
                            errors="replace", timeout=240)
    if (result.returncode == 0) != success:
        raise AssertionError(f"unexpected child exit {result.returncode}: {result.stderr}")
    return result


def selection(install, launcher):
    current = install / "current"
    return launcher.read_bytes(), os.readlink(current) if current.is_symlink() else None


def exercise(args, report):
    old, old_archive, old_hash = package(args.previous, args.target)
    new, new_archive, new_hash = package(args.current, args.target)
    if version(old["version"]) >= version(new["version"]):
        raise ValueError("previous source version must be lower; relabeling artifacts is forbidden")
    if old["commit"] == new["commit"] or old_hash == new_hash:
        raise ValueError("two different source revisions and built artifacts are required")
    windows = args.target == "win32-x64"
    if windows != (os.name == "nt"):
        raise ValueError("acceptance must run on the package's real operating system")
    report.update({"versions": {"previous": old["version"], "current": new["version"]},
                   "sourceCommits": {"previous": old["commit"], "current": new["commit"]},
                   "archiveSha256": {"previous": old_hash, "current": new_hash}})
    with tempfile.TemporaryDirectory(prefix="nekostream-native-update-") as temporary:
        root = Path(temporary).resolve()
        checkout = Path(__file__).resolve().parents[2]
        if root.is_relative_to(checkout):
            raise ValueError("acceptance root must be outside the build checkout")
        report["checks"]["installAndWorkingDirectoryOutsideCheckout"] = True
        install, data, home = root / "installed app", root / "user data", root / "home"
        work = root / "working directory"
        for path in (data, home, work):
            path.mkdir()
        web = root / "server"
        for metadata, archive in ((old, old_archive), (new, new_archive)):
            destination = web / "download" / ("v" + metadata["version"])
            destination.mkdir(parents=True)
            # Hardlinks keep a full CEF archive on disk without allocating a
            # second in-memory archive or mutating the artifact under test.
            try:
                os.link(archive, destination / archive.name)
            except OSError:
                shutil.copyfile(archive, destination / archive.name)
            shutil.copyfile(Path(str(archive) + ".sha256"), destination / (archive.name + ".sha256"))
        state = {"bad_checksum": False}

        class Handler(http.server.SimpleHTTPRequestHandler):
            def __init__(self, *values, **options):
                super().__init__(*values, directory=str(web), **options)

            def do_GET(self):
                if self.path == "/latest":
                    body = json.dumps({"tag_name": "v" + new["version"], "draft": False,
                                       "prerelease": False, "html_url": "https://example.invalid/release"}).encode()
                elif state["bad_checksum"] and self.path.endswith(new_archive.name + ".sha256"):
                    body = ("0" * 64 + "  " + new_archive.name + "\n").encode()
                else:
                    return super().do_GET()
                self.send_response(200)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, *_values):
                pass

        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            base = f"http://127.0.0.1:{server.server_port}"
            env = {key: value for key, value in os.environ.items()
                   if not key.upper().startswith(("NEKOSTREAM_", "CEF_", "RUST_ANYTHING_"))
                   and key.upper() not in ("LD_LIBRARY_PATH", "LD_PRELOAD", "CHROME_DEVEL_SANDBOX")}
            env.update({"HOME": str(home), "USERPROFILE": str(home),
                        "XDG_DATA_HOME": str(home / "data"), "LOCALAPPDATA": str(home / "local"),
                        "APPDATA": str(home / "roaming"),
                        "NEKOSTREAM_INSTALL_DIR": str(install),
                        "NEKOSTREAM_BIN_DIR": str(install / "bin"),
                        "NEKOSTREAM_VERSION": "v" + old["version"],
                        "NEKOSTREAM_RELEASE_BASE_URL": base,
                        "NEKOSTREAM_UPDATE_API_URL": base + "/latest"})
            report["checks"]["isolatedHomeAndNoCefEnvironment"] = True
            installer = args.current / ("install.ps1" if windows else "install.sh")
            command = (["pwsh", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", str(installer)]
                       if windows else ["sh", str(installer)])
            run(command, work, env)
            launcher = install / "bin" / ("nekostream.cmd" if windows else "nekostream")
            old_binary = install / "releases" / ("v" + old["version"]) / ("nekostream.exe" if windows else "nekostream")
            assert run([str(old_binary), "--version"], work, env).stdout.strip() == "nekostream v" + old["version"]
            report["checks"]["cleanInstallActualPreviousPackage"] = True
            fixtures = {"history.json": b'["acceptance history"]\n',
                        "auth-sessions.json": b'{"acceptance":"inert session marker"}\n',
                        "settings.json": b'{"defaultProvider":"anime47"}\n'}
            for name, content in fixtures.items():
                (data / name).write_bytes(content)
            cli = [str(old_binary), "--json", "--provider", "anime47", "--data-dir", str(data)]
            checked = json.loads(run(cli + ["update", "--check"], work, env).stdout)["data"]
            assert checked["available"] and checked["latestVersion"] == "v" + new["version"]
            report["checks"]["realVersionIncreaseDetected"] = True
            before = selection(install, launcher)
            state["bad_checksum"] = True
            rejected = run(cli + ["update"], work, env, success=False)
            assert "SHA-256" in rejected.stderr and selection(install, launcher) == before
            report["checks"]["badChecksumPreservedSelection"] = True
            state["bad_checksum"] = False
            result = json.loads(run(cli + ["update"], work, env).stdout)["data"]
            assert result["updated"] and result["restarted"] and result["version"] == "v" + new["version"]
            report["checks"]["actualUpdaterApplied"] = True
            report["checks"]["actualUpdatedCliRestartedSuccessfully"] = True
            assert selection(install, launcher) != before
            if windows:
                # Match the tested raw CMD /s /c quoting contract. Only the fixed
                # command travels in CMD source; the path travels through env.
                launch_env = dict(env, NEKOSTREAM_ACCEPTANCE_LAUNCHER=str(launcher))
                launch = 'cmd.exe /d /v:off /s /c ""%NEKOSTREAM_ACCEPTANCE_LAUNCHER%" --version"'
                launched = run(launch, work, launch_env)
            else:
                launched = run([str(launcher), "--version"], work, env)
            assert launched.stdout.strip() == "nekostream v" + new["version"]
            report["checks"]["globalLauncherUsesCurrentVersion"] = True
            releases = [path for path in (install / "releases").iterdir()
                        if path.name.startswith("v" + new["version"] + "-")]
            assert len(releases) == 1
            new_binary = releases[0] / ("nekostream.exe" if windows else "nekostream")
            doctor = json.loads(run([str(new_binary), "--json", "--provider", "anime47", "--data-dir", str(data), "doctor"], work, env).stdout)["data"]
            assert doctor["cliVersion"] == new["version"] and doctor["provider"] == "anime47"
            assert Path(doctor["dataDir"]).resolve() == data
            assert doctor["playerStatus"] == "available"
            # Rust canonicalizes Windows paths with an extended-length prefix,
            # while pathlib may retain the ordinary spelling.
            # Compare the actual directory identity, including junctions and
            # case aliases, instead of treating equivalent spellings as a
            # runtime-discovery failure.
            assert Path(doctor["playerDir"]).samefile(releases[0] / "player")
            assert all((data / name).read_bytes() == content for name, content in fixtures.items())
            report["checks"]["historySessionSettingsBytesPreserved"] = True
            report["checks"]["providerDataAndPackagedRuntimeAvailable"] = True
            report["checks"]["oldReleaseStillAvailable"] = old_binary.is_file()
            assert report["checks"]["oldReleaseStillAvailable"]
        finally:
            server.shutdown()
            server.server_close()
            thread.join()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--previous", type=Path, required=True)
    parser.add_argument("--current", type=Path, required=True)
    parser.add_argument("--target", choices=("linux-x64", "win32-x64"), required=True)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    args.previous, args.current = args.previous.resolve(), args.current.resolve()
    report = {"schemaVersion": 1, "target": args.target, "source": "actual-native-package-update",
              "passed": False, "checks": {}, "cleanMachineVerified": False,
              "postSwitchFailureRollbackVerified": False,
              "limitations": ["Release archives are served over a loopback endpoint; no public release is created.",
                              "Post-switch forced restart failure is covered by tests/update.rs, not this actual-package run.",
                              "Successful restart is observed through the real updater result; provider/data/runtime are additionally checked with the updated CLI doctor."]}
    try:
        exercise(args, report)
        report["passed"] = True
        report["cleanMachineVerified"] = os.environ.get("GITHUB_ACTIONS") == "true"
    finally:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
