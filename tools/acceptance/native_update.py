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
import sqlite3
import subprocess
import tempfile
import threading

AUTH_FIXTURE = f"gcm1:{'00' * 12}:{'00' * 16}:AA=="
SQLITE_STORAGE_VERSION = (2026, 12, 6)


def user_fixtures():
    return (
        {"defaultProvider": "anime47", "discordRpcEnabled": False},
        [{"provider": "anime47", "animeId": "acceptance-history"}],
    )


def seed_user_database(data):
    """Create current-schema user state without relying on legacy JSON files."""
    settings, history = user_fixtures()
    connection = sqlite3.connect(data / "nekostream.db")
    try:
        connection.executescript("""
            CREATE TABLE json_documents (
                name TEXT PRIMARY KEY NOT NULL,
                value TEXT NOT NULL
            ) WITHOUT ROWID;
            CREATE TABLE auth_sessions (
                provider TEXT PRIMARY KEY NOT NULL,
                encrypted_payload TEXT NOT NULL
            ) WITHOUT ROWID;
            CREATE TABLE app_state (
                key TEXT PRIMARY KEY NOT NULL,
                value TEXT NOT NULL
            ) WITHOUT ROWID;
            PRAGMA user_version = 1;
        """)
        connection.executemany(
            "INSERT INTO json_documents(name, value) VALUES (?, ?)",
            [("settings.json", json.dumps(settings, separators=(",", ":"))),
             ("history.json", json.dumps(history, separators=(",", ":")))],
        )
        connection.execute(
            "INSERT INTO auth_sessions(provider, encrypted_payload) VALUES (?, ?)",
            ("anime47", AUTH_FIXTURE),
        )
        connection.commit()
    finally:
        connection.close()
    return settings, history


def seed_legacy_user_data(data):
    """Seed files read by native packages predating SQLite storage."""
    settings, history = user_fixtures()
    fixtures = {
        "settings.json": settings,
        "history.json": history,
        "auth-sessions.json": {"anime47": AUTH_FIXTURE},
    }
    for name, value in fixtures.items():
        (data / name).write_text(json.dumps(value, separators=(",", ":")) + "\n",
                                 encoding="utf-8")
    return settings, history


def assert_user_database(data, settings, history):
    connection = sqlite3.connect(data / "nekostream.db")
    try:
        documents = dict(connection.execute(
            "SELECT name, value FROM json_documents WHERE name IN (?, ?)",
            ("settings.json", "history.json"),
        ))
        sessions = dict(connection.execute(
            "SELECT provider, encrypted_payload FROM auth_sessions"
        ))
    finally:
        connection.close()
    assert json.loads(documents["settings.json"]) == settings
    assert json.loads(documents["history.json"]) == history
    assert sessions == {"anime47": AUTH_FIXTURE}


def assert_legacy_data_migrated(data):
    remaining = [name for name in ("settings.json", "history.json", "auth-sessions.json")
                 if (data / name).exists()]
    assert not remaining, f"legacy state was not fully migrated: {remaining}"


def assert_unauthenticated(binary, data, env, cwd):
    status = json.loads(run(
        [str(binary), "--json", "--provider", "anime47", "--data-dir", str(data),
         "auth", "status"], cwd, env,
    ).stdout)["data"]
    assert status["authenticated"] is False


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


def storage_mode(previous, current):
    """Select fixtures based on when the previous package adopted SQLite."""
    mode = "sqlite" if version(previous) >= SQLITE_STORAGE_VERSION else "legacy-json"
    if mode == "legacy-json" and version(current) < SQLITE_STORAGE_VERSION:
        raise ValueError("a pre-SQLite previous package requires a current package with JSON-to-SQLite migration")
    return mode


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
    previous_storage_mode = storage_mode(old["version"], new["version"])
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
            if previous_storage_mode == "sqlite":
                settings, history = seed_user_database(data)
            else:
                settings, history = seed_legacy_user_data(data)
            cli = [str(old_binary), "--json", "--provider", "anime47", "--data-dir", str(data)]
            assert_unauthenticated(old_binary, data, env, work)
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
            assert_user_database(data, settings, history)
            if previous_storage_mode == "legacy-json":
                assert_legacy_data_migrated(data)
            assert_unauthenticated(new_binary, data, env, work)
            report["checks"]["userDataPreservedThroughStorageMigration"] = True
            if previous_storage_mode == "legacy-json":
                report["checks"]["legacyJsonMigratedToSqlite"] = True
            else:
                report["checks"]["existingSqliteStatePreserved"] = True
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
