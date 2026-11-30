#!/usr/bin/env python3
"""Publish an exact successful main build; never execute downloaded artifacts."""

import argparse
import base64
import hashlib
import json
import os
import re
import shutil
import subprocess
import tarfile
import tempfile
import zipfile
from pathlib import Path

EXPECTED = {
    "linux-x64": "nekostream-linux-x64.tar.gz",
    "win32-x64": "nekostream-win32-x64.zip",
}


class GitHub:
    def __init__(self, repo):
        if not re.fullmatch(r"[\w.-]+/[\w.-]+", repo):
            raise ValueError("Invalid repository")
        self.repo = repo

    def api(self, path, *, payload=None, missing_ok=False):
        args = ["gh", "api", f"repos/{self.repo}/{path}"]
        data = None
        if payload is not None:
            args += ["--method", "POST", "--input", "-"]
            data = json.dumps(payload)
        result = subprocess.run(args, input=data, text=True, capture_output=True)
        if result.returncode:
            if missing_ok and "(HTTP 404)" in result.stderr:
                return None
            raise RuntimeError(result.stderr.strip())
        return json.loads(result.stdout)

    def patch(self, path, payload):
        result = subprocess.run(
            ["gh", "api", f"repos/{self.repo}/{path}", "--method", "PATCH", "--input", "-"],
            input=json.dumps(payload), text=True, capture_output=True, check=True,
        )
        return json.loads(result.stdout)

    def pages(self, path, key=None):
        items = []
        for page in range(1, 100):
            separator = "&" if "?" in path else "?"
            result = self.api(f"{path}{separator}per_page=100&page={page}")
            chunk = result[key] if key else result
            items.extend(chunk)
            if len(chunk) < 100:
                return items
        raise ValueError("Too many API pages")

    def source(self, path, sha):
        result = self.api(f"contents/{path}?ref={sha}")
        return base64.b64decode(result["content"], validate=False)

    def download(self, path, destination, *, asset=False):
        args = ["gh", "api", f"repos/{self.repo}/{path}"]
        if asset:
            args += ["-H", "Accept: application/octet-stream"]
        with destination.open("wb") as output:
            subprocess.run(args, stdout=output, check=True)

    def tag_sha(self, tag):
        ref = self.api(f"git/ref/tags/{tag}", missing_ok=True)
        if ref is None:
            return None
        obj = ref["object"]
        for _ in range(5):
            if obj["type"] == "commit":
                return obj["sha"]
            if obj["type"] != "tag":
                break
            obj = self.api(f"git/tags/{obj['sha']}")["object"]
        raise ValueError("Tag does not resolve to a commit")


def validate_run(run, repo):
    if run.get("status") != "completed" or run.get("conclusion") != "success":
        raise ValueError("Rust CLI run must have completed successfully")
    if run.get("path") != ".github/workflows/rust-cli.yml" or run.get("name") != "Rust CLI":
        raise ValueError("Source run is not Rust CLI")
    if any(run.get(key, {}).get("full_name") != repo for key in ("repository", "head_repository")):
        raise ValueError("Source run must belong to this repository, including its head")
    if run.get("head_branch") != "main" or run.get("event") not in {"push", "workflow_dispatch"}:
        raise ValueError("Source run must be a main push or manual build")
    sha = run.get("head_sha", "")
    if not re.fullmatch(r"[a-f0-9]{40}", sha):
        raise ValueError("Invalid build source SHA")
    return sha


def version_key(version):
    if not re.fullmatch(r"v?\d+\.\d+\.\d+", version):
        raise ValueError(f"Expected a stable numeric Cargo version: {version}")
    return tuple(map(int, version.removeprefix("v").split(".")))


def select_artifacts(artifacts):
    selected = {}
    for artifact in artifacts:
        name = artifact.get("name", "")
        target = name.removeprefix("native-package-")
        if name != f"native-package-{target}" or target not in EXPECTED:
            continue
        if artifact.get("expired") or artifact.get("size_in_bytes", 0) <= 0 or target in selected:
            raise ValueError("Expired, empty or duplicate native artifact")
        if not isinstance(artifact.get("id"), int):
            raise ValueError("Invalid artifact ID")
        selected[target] = artifact
    if set(selected) != set(EXPECTED):
        raise ValueError("Both Linux and Windows artifacts are required")
    return selected


def sha256(path):
    digest = hashlib.sha256()
    with Path(path).open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def validate_package(directory, target, version):
    archive = Path(directory) / EXPECTED[target]
    checksum = Path(str(archive) + ".sha256")
    if not archive.is_file() or not archive.stat().st_size or not checksum.is_file():
        raise ValueError(f"Missing package/checksum for {target}")
    expected = re.fullmatch(r"([a-fA-F0-9]{64})  " + re.escape(archive.name) + r"\n?", checksum.read_text())
    if not expected or expected[1].lower() != sha256(archive):
        raise ValueError(f"Checksum mismatch for {target}")
    name = f"nekostream-{target}/player/player-bundle.json"
    if target == "linux-x64":
        with tarfile.open(archive, "r:gz") as package:
            members = [entry for entry in package if entry.name.removeprefix("./") == name]
            if len(members) != 1 or not members[0].isfile() or members[0].size > 1024 * 1024:
                raise ValueError("Invalid package manifest")
            manifest = json.load(package.extractfile(members[0]))
    else:
        with zipfile.ZipFile(archive) as package:
            members = [entry for entry in package.infolist() if entry.filename == name]
            if len(members) != 1 or members[0].file_size > 1024 * 1024:
                raise ValueError("Invalid package manifest")
            manifest = json.loads(package.read(members[0]))
    if manifest.get("schemaVersion") != 1 or manifest.get("cliVersion") != version:
        raise ValueError(f"Bundle version mismatch for {target}")


def release_action(tag_sha, source_sha, release):
    if tag_sha is not None and tag_sha != source_sha:
        return "skip-tag"
    if release:
        if not release.get("draft"):
            if tag_sha != source_sha:
                raise ValueError("Published release tag is missing")
            return "done"
        if release.get("target_commitish") != source_sha:
            raise ValueError("Draft was created for another source commit")
        return "resume"
    return "create"


def download_packages(api, artifacts, assets):
    for target, artifact in artifacts.items():
        with tempfile.TemporaryDirectory() as temp:
            bundle = Path(temp) / "artifact.zip"
            # Pin the API artifact ID, not a moving name/latest-build lookup.
            api.download(f"actions/artifacts/{artifact['id']}/zip", bundle)
            with zipfile.ZipFile(bundle) as archive:
                expected = {EXPECTED[target], EXPECTED[target] + ".sha256"}
                entries = archive.infolist()
                if {entry.filename for entry in entries} != expected or len(entries) != 2:
                    raise ValueError(f"Unexpected files in {target} artifact")
                for entry in entries:
                    if entry.is_dir() or not 0 < entry.file_size < 2_000_000_000:
                        raise ValueError("Invalid artifact file")
                    with archive.open(entry) as source, (assets / entry.filename).open("wb") as dest:
                        shutil.copyfileobj(source, dest)


def ensure_assets(api, release, assets):
    expected = {path.name: path for path in assets.iterdir()}
    existing = {asset["name"]: asset for asset in release["assets"]}
    if set(existing) - set(expected) or len(existing) != len(release["assets"]):
        raise ValueError("Unexpected assets in release draft")
    for name, path in expected.items():
        if name in existing:
            asset = existing[name]
            if asset["size"] != path.stat().st_size:
                raise ValueError(f"Draft asset differs: {name}")
            digest = asset.get("digest")
            if not digest:
                with tempfile.TemporaryDirectory() as temp:
                    remote = Path(temp) / name
                    api.download(f"releases/assets/{asset['id']}", remote, asset=True)
                    digest = "sha256:" + sha256(remote)
            if digest != "sha256:" + sha256(path):
                raise ValueError(f"Draft asset differs: {name}")
        else:
            if not api.api(f"releases/{release['id']}")["draft"]:
                raise ValueError("Release was published while uploading assets")
            subprocess.run(["gh", "release", "upload", release["tag_name"], str(path), "--repo", api.repo], check=True)
    current = api.api(f"releases/{release['id']}")
    if not current["draft"] or {asset["name"] for asset in current["assets"]} != set(expected):
        raise ValueError("Release draft is incomplete or already published")


def publish(api, run_id):
    run = api.api(f"actions/runs/{run_id}")
    source_sha = validate_run(run, api.repo)
    workflow = api.api("actions/workflows/rust-cli.yml")
    if run.get("workflow_id") != workflow["id"]:
        raise ValueError("Source workflow ID mismatch")
    import tomllib
    version = tomllib.loads(api.source("Cargo.toml", source_sha).decode())["package"]["version"]
    version_key(version)
    tag = f"v{version}"
    tag_sha = api.tag_sha(tag)
    release = api.api(f"releases/tags/{tag}", missing_ok=True)
    if release is None:
        # The tags endpoint excludes draft releases. Find a matching draft so a
        # retry can resume instead of attempting a second release.
        release = next((item for item in api.pages("releases") if item.get("tag_name") == tag), None)
    action = release_action(tag_sha, source_sha, release)
    if action in {"skip-tag", "done"}:
        print(f"{tag}: {'already published' if action == 'done' else 'tag belongs to another commit; bump version for a new release'}; no changes")
        return
    artifacts = select_artifacts(api.pages(f"actions/runs/{run_id}/artifacts", "artifacts"))
    with tempfile.TemporaryDirectory() as temp:
        assets = Path(temp)
        download_packages(api, artifacts, assets)
        for target in EXPECTED:
            validate_package(assets, target, version)
        for name in ("install.sh", "install.ps1"):
            content = api.source(name, source_sha)
            if not content:
                raise ValueError(f"Empty installer: {name}")
            (assets / name).write_bytes(content)
        (assets / "installers.sha256").write_text("".join(
            f"{sha256(assets / name)}  {name}\n" for name in ("install.sh", "install.ps1")
        ))
        if tag_sha is None:
            api.api("git/refs", payload={"ref": f"refs/tags/{tag}", "sha": source_sha})
        if action == "create":
            notes = api.api("releases/generate-notes", payload={"tag_name": tag, "target_commitish": source_sha})
            body = notes["body"] + f"\n\nBuilt from `{source_sha}` in [Rust CLI run {run_id}]({run['html_url']}).\n"
            release = api.api("releases", payload={
                "tag_name": tag, "target_commitish": source_sha, "name": f"NekoStream {tag}",
                "body": body, "draft": True, "prerelease": False,
            })
        ensure_assets(api, release, assets)
        if api.tag_sha(tag) != source_sha:
            raise ValueError("Tag changed while publishing")
        newer = False
        for other in api.pages("releases"):
            if other["draft"] or other["prerelease"]:
                continue
            try:
                newer |= version_key(other["tag_name"]) > version_key(version)
            except ValueError:
                pass
        published = api.patch(f"releases/{release['id']}", {"draft": False, "make_latest": "false" if newer else "true"})
        print(f"Published {published['html_url']} from Rust CLI run {run_id}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-id", required=True, type=int)
    args = parser.parse_args()
    if args.run_id <= 0:
        parser.error("run-id must be positive")
    publish(GitHub(os.environ["GITHUB_REPOSITORY"]), args.run_id)


if __name__ == "__main__":
    main()
