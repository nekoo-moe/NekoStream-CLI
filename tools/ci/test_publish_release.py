import hashlib
import io
import json
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import publish_release as publisher

REPO = "owner/project"
SHA = "a" * 40
VERSION = "2026.11.7"


def trusted_run():
    return {
        "status": "completed", "conclusion": "success", "name": "Rust CLI",
        "path": ".github/workflows/rust-cli.yml", "workflow_id": 123,
        "repository": {"full_name": REPO}, "head_repository": {"full_name": REPO},
        "head_branch": "main", "event": "push", "head_sha": SHA,
        "html_url": "https://github.com/owner/project/actions/runs/42",
    }


def make_package(directory, target, version=VERSION, packages=publisher.EXPECTED):
    archive = directory / packages[target]
    manifest = json.dumps({"schemaVersion": 1, "cliVersion": version}).encode()
    root = "nekostream-desktop" if packages == publisher.DESKTOP else "nekostream"
    member = f"{root}-{target}/player/player-bundle.json"
    if target == "linux-x64":
        with tarfile.open(archive, "w:gz") as package:
            info = tarfile.TarInfo(member)
            info.size = len(manifest)
            package.addfile(info, io.BytesIO(manifest))
    else:
        with zipfile.ZipFile(archive, "w") as package:
            package.writestr(member, manifest)
    checksum = Path(str(archive) + ".sha256")
    checksum.write_text(f"{publisher.sha256(archive)}  {archive.name}\n")
    return archive, checksum


class ValidationTests(unittest.TestCase):
    def test_trusted_main_run(self):
        self.assertEqual(publisher.validate_run(trusted_run(), REPO), SHA)

    def test_reject_untrusted_or_failed_runs(self):
        cases = {
            "conclusion": "failure", "status": "in_progress", "event": "pull_request",
            "head_branch": "feature", "path": ".github/workflows/other.yml",
            "head_sha": "main", "name": "Other", "head_repository": {"full_name": "fork/project"},
            "repository": {"full_name": "other/repo"},
        }
        for key, value in cases.items():
            with self.subTest(field=key), self.assertRaises(ValueError):
                publisher.validate_run({**trusted_run(), key: value}, REPO)
        with self.assertRaises(ValueError):
            publisher.validate_run({**trusted_run(), "head_repository": {}}, REPO)

    def test_exact_artifact_pair(self):
        artifacts = [{"name": f"native-package-{target}", "id": index, "size_in_bytes": 20, "expired": False}
                     for index, target in enumerate(publisher.EXPECTED, 1)]
        self.assertEqual(set(publisher.select_artifacts(artifacts)), set(publisher.EXPECTED))
        for invalid in (artifacts[:1], artifacts + [artifacts[0]],
                        [dict(artifacts[0], expired=True), artifacts[1]]):
            with self.assertRaises(ValueError):
                publisher.select_artifacts(invalid)

    def test_package_integrity_and_bundled_version(self):
        for target in publisher.EXPECTED:
            with self.subTest(target=target), tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                archive, checksum = make_package(root, target)
                publisher.validate_package(root, target, VERSION)
                with self.assertRaises(ValueError):
                    publisher.validate_package(root, target, "2026.11.8")
                checksum.write_text("0" * 64 + f"  {archive.name}\n")
                with self.assertRaises(ValueError):
                    publisher.validate_package(root, target, VERSION)

    def test_tag_collision_and_retry(self):
        self.assertEqual(publisher.release_action(None, SHA, None), "create")
        self.assertEqual(publisher.release_action(SHA, SHA, None), "create")
        self.assertEqual(publisher.release_action("b" * 40, SHA, None), "skip-tag")
        self.assertEqual(publisher.release_action(SHA, SHA, {"draft": False}), "done")
        self.assertEqual(publisher.release_action(SHA, SHA, {"draft": True, "target_commitish": SHA}), "resume")
        with self.assertRaises(ValueError):
            publisher.release_action(SHA, SHA, {"draft": True, "target_commitish": "other"})

    def test_calendar_versions_compare_numerically(self):
        self.assertGreater(publisher.version_key("2026.11.10"), publisher.version_key("v2026.11.9"))
        for version in ("2026.11.7-dev", "main", "../../escape"):
            with self.assertRaises(ValueError):
                publisher.version_key(version)

    def test_annotated_tag_is_peeled(self):
        api = publisher.GitHub(REPO)
        with patch.object(api, "api", side_effect=[{"object": {"type": "tag", "sha": "b" * 40}},
                                                  {"object": {"type": "commit", "sha": SHA}}]):
            self.assertEqual(api.tag_sha("v" + VERSION), SHA)

    def test_artifact_zip_cannot_write_outside_assets(self):
        class API:
            def download(self, path, destination):
                with zipfile.ZipFile(destination, "w") as bundle:
                    bundle.writestr("../escape", b"bad")
        with tempfile.TemporaryDirectory() as temp, self.assertRaises(ValueError):
            publisher.download_packages(API(), {"linux-x64": {"id": 1}}, Path(temp))

    def test_draft_retry_accepts_only_matching_assets(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "asset").write_bytes(b"correct")
            release = {"id": 1, "draft": True, "assets": [
                {"name": "asset", "size": 7, "digest": "sha256:" + publisher.sha256(root / "asset")}
            ]}
            class API:
                def api(self, path):
                    return release
            publisher.ensure_assets(API(), release, root)
            release["assets"][0]["digest"] = "sha256:" + "0" * 64
            with self.assertRaises(ValueError):
                publisher.ensure_assets(API(), release, root)


class PublishIntegrationTests(unittest.TestCase):
    def test_new_release_uses_exact_source_and_does_not_demote_latest(self):
        api = self.run_publish("cli")
        self.assertEqual(len(api.release["assets"]), 7)
        self.assertFalse(api.release["prerelease"])
        self.assertEqual(api.published, {"draft": False, "make_latest": "false"})

    def test_desktop_bump_publishes_only_desktop_at_build_sha(self):
        api = self.run_publish("desktop")
        self.assertEqual(api.release["tag_name"], "desktop-v0.10.0")
        self.assertEqual(api.release["target_commitish"], SHA)
        self.assertTrue(api.release["prerelease"])
        self.assertEqual(api.published, {"draft": False, "prerelease": True, "make_latest": "false"})
        self.assertEqual({a["name"] for a in api.release["assets"]},
                         {name + suffix for name in [*publisher.DESKTOP.values(), *publisher.SETUP.values()]
                          for suffix in ("", ".sha256")})
        self.assertEqual(api.source_reads, [("desktop/Cargo.toml", SHA), ("Cargo.toml", SHA)])

    def test_desktop_existing_tag_and_rollback_skip_before_download(self):
        for tag, version in [("b" * 40, "0.10.0"), (None, "0.8.0")]:
            with self.subTest(version=version):
                api = self.run_publish("desktop", tag, version)
                self.assertIsNone(api.release)
                self.assertEqual(api.downloads, [])
                self.assertIsNone(api.published)
                self.assertEqual(api.tag, tag)

    def run_publish(self, product, initial_tag=None, desktop_version="0.10.0"):
        desktop = product == "desktop"
        class API:
            repo = REPO
            def __init__(self):
                self.tag = initial_tag
                self.release = None
                self.downloads = []
                self.source_reads = []
                self.published = None
            def source(self, path, sha):
                self.source_reads.append((path, sha))
                if path == "desktop/Cargo.toml":
                    return f'[package]\nversion = "{desktop_version}"\n'.encode()
                if path == "Cargo.toml":
                    return b'[package]\nversion = "2026.11.7"\n'
                return f"installer from {sha}: {path}".encode()
            def tag_sha(self, tag):
                return self.tag
            def pages(self, path, key=None):
                if path == "releases":
                    return [{"tag_name": "v2026.11.8", "draft": False, "prerelease": False},
                            {"tag_name": "desktop-v0.9.0", "draft": False, "prerelease": True}]
                return [{"name": prefix + target, "id": index + offset, "size_in_bytes": 20, "expired": False}
                        for prefix, offset in [("native-package-", 0), ("desktop-preview-", 2)]
                        for index, target in enumerate(publisher.EXPECTED, 1)]
            def api(self, path, *, payload=None, missing_ok=False):
                if path == "actions/runs/42": return trusted_run()
                if path == "actions/workflows/rust-cli.yml": return {"id": 123}
                if path.startswith("releases/tags/"): return None
                if path == "git/refs": self.tag = payload["sha"]; return {}
                if path == "releases/generate-notes": return {"body": "Changes"}
                if path == "releases":
                    self.release = {**payload, "id": 1, "assets": []}
                    return self.release
                if path == "releases/1": return self.release
                raise AssertionError(path)
            def download(self, path, destination):
                self.downloads.append(path)
                target = "linux-x64" if path.endswith(("/1/zip", "/3/zip")) else "win32-x64"
                with tempfile.TemporaryDirectory() as temp:
                    files = make_package(Path(temp), target, packages=publisher.DESKTOP if desktop else publisher.EXPECTED)
                    if desktop:
                        installer = Path(temp) / publisher.SETUP[target]
                        installer.write_bytes(b"installer")
                        digest = Path(str(installer) + ".sha256")
                        digest.write_text(f"{publisher.sha256(installer)}  {installer.name}\n")
                        files += (installer, digest)
                    with zipfile.ZipFile(destination, "w") as bundle:
                        for file in files:
                            bundle.write(file, file.name)
            def patch(self, path, payload):
                self.published = payload
                return {"html_url": "https://github.com/release"}
        api = API()
        def upload(args, check):
            self.assertEqual(args[:3], ["gh", "release", "upload"])
            file = Path(args[4])
            api.release["assets"].append({"name": file.name, "size": file.stat().st_size,
                                          "digest": "sha256:" + publisher.sha256(file)})
        with patch.object(publisher.subprocess, "run", side_effect=upload):
            publisher.publish(api, 42, product)
        if api.release:
            ids = (3, 4) if desktop else (1, 2)
            self.assertEqual(api.downloads, [f"actions/artifacts/{i}/zip" for i in ids])
            self.assertTrue(all(sha == SHA for _, sha in api.source_reads))
            self.assertEqual(api.tag, SHA)
        return api


if __name__ == "__main__":
    unittest.main()
