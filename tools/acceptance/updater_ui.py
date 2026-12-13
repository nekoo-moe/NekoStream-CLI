#!/usr/bin/env python3
"""Exercise updater progress through the real CLI in an isolated Unix PTY.

All downloads and installed files are synthetic, loopback fixtures. No real
installation, release, provider session or account is read or modified.
"""
import argparse
import errno
import fcntl
import hashlib
import http.server
import io
import json
import os
from pathlib import Path
import pty
import re
import select
import signal
import sqlite3
import struct
import subprocess
import tarfile
import tempfile
import termios
import threading
import time
import unicodedata

TAG = "v9999.1.0"
ASSET = "nekostream-linux-x64.tar.gz"
PACKAGE = "nekostream-linux-x64"
AUTH_FIXTURE = f"gcm1:{'00' * 12}:{'00' * 16}:AA=="


def seed_user_database(data):
    """Create the current SQLite schema with representative user state."""
    settings = {"defaultProvider": "anime47", "discordRpcEnabled": False}
    history = [{"provider": "anime47", "animeId": "acceptance-history"}]
    database = data / "nekostream.db"
    connection = sqlite3.connect(database)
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


def assert_unauthenticated(binary, data, env):
    result = subprocess.run(
        [str(binary), "--json", "--provider", "anime47", "--data-dir", str(data),
         "auth", "status"],
        env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=20,
    )
    assert result.returncode == 0, result.stderr.decode(errors="replace")
    assert json.loads(result.stdout)["data"]["authenticated"] is False


def compact_frames(text, columns):
    """Read only the three rows owned by the updater, not the shared header."""
    frames = re.findall(r"\x1b\[\?2026h(.*?)\x1b\[\?2026l", text, re.S)
    assert len(frames) >= 3, "missing repeated in-place progress frames"
    assert text.count("\x1b[2J") == 1, "updater repeatedly cleared the complete screen"
    rows = []
    anchor = None
    for frame in frames:
        writes = re.findall(r"\x1b\[(\d+);(\d+)H\x1b\[2K([^\x1b]*)", frame)
        assert len(writes) == 3, f"updater must replace exactly three rows: {writes!r}"
        positions = [(int(row), int(column)) for row, column, _ in writes]
        if anchor is None:
            anchor = positions[0][0]
        assert positions == [(anchor + offset, 1) for offset in range(3)], positions
        content = []
        for _, _, line in writes:
            assert not any(c in line for c in "\r\n"), "progress accumulated extra lines"
            width = sum(0 if unicodedata.combining(c) else
                        2 if unicodedata.east_asian_width(c) in ("F", "W") else 1
                        for c in line)
            assert width < columns, f"progress wrapped: {line!r}"
            content.append(line)
        rows.append(content)
    return rows


def phase_sequence(frames, columns, broken):
    """Fast phases must get their own acknowledged frame in the same rows."""
    compact = columns - 4 < 60
    phases = (["Đang tải", "Xác minh", "Giải nén", "Kiểm tra gói", "Cài đặt", "Hoàn tất"]
              if compact else
              ["Đang tải gói cập nhật", "Xác minh SHA-256", "Giải nén gói cập nhật",
               "Kiểm tra CLI và player CEF", "Cài đặt và chuyển phiên bản", "Cài đặt hoàn tất"])
    if broken:
        phases = phases[:2] + ["Thất bại" if compact else "Cập nhật chưa hoàn tất"]
    observed = [frame[0].strip()[2:].split(" · ", 1)[0] for frame in frames]
    cursor = 0
    for phase in phases:
        following = next((index for index in range(cursor, len(observed))
                          if observed[index] == phase), None)
        assert following is not None, f"missing ordered phase {phase!r}: {observed!r}"
        cursor = following + 1
    # A completed archive download is not a claim that installation is complete.
    after_download = observed.index(phases[1])
    assert all("%" not in frame[1] for frame in frames[after_download:]), (
        "archive percentage leaked into verification or installation")


def filled_progress(frames):
    """Measure the actual block cells, including fractional eighth blocks."""
    weights = {block: eighths for eighths, block in enumerate("░▏▎▍▌▋▊▉█")}
    bars = []
    for frame in frames:
        match = re.search(r"\[([░▏▎▍▌▋▊▉█]+)\]\s+(\d+)%", frame[1])
        if match:
            bar, percent = match.groups()
            bars.append((bar, int(percent), sum(weights[block] for block in bar)))
    assert len(bars) >= 3, "missing measured download progress"
    assert len({len(bar) for bar, _, _ in bars}) == 1, "download bar changed width"
    fills = [fill for _, _, fill in bars]
    percentages = [percent for _, percent, _ in bars]
    assert fills == sorted(fills), "download block fill moved backwards"
    assert percentages == sorted(percentages), "download percentage moved backwards"
    assert percentages[0] == 0 and percentages[-1] == 100, percentages
    assert all(block == "█" for block in bars[-1][0]), "100% left unfilled blocks"
    assert any(0 < percent < 100 for percent in percentages), percentages
    assert any(any(block in "▏▎▍▌▋▊▉" for block in bar) for bar, _, _ in bars), (
        "download bar never displayed a fractional block")
    for bar, percent, fill in bars:
        assert abs(percent - fill * 100 / (len(bar) * 8)) < 1.5, (
            f"block fill does not match measured percentage: {bar!r} {percent}%")


def archive():
    output = io.BytesIO()
    files = {
        "nekostream": b'#!/bin/sh\nif [ "$1" = "--version" ]; then sleep 0.2; echo "nekostream v9999.1.0"; else echo "fixture restarted"; fi\n',
        "player/nekostream-player": b"fixture",
        "player/player-bundle.json": json.dumps({"schemaVersion": 1,
            "cliVersion": TAG[1:], "cefVersion": "fixture"}).encode(),
        "player/cef/padding": b"x" * (1024 * 1024),
    }
    for name in ("libcef.so", "icudtl.dat", "resources.pak", "chrome_100_percent.pak",
                 "chrome_200_percent.pak", "locales/en-US.pak"):
        files["player/cef/" + name] = b"fixture"
    with tarfile.open(fileobj=output, mode="w:gz", compresslevel=0) as package:
        for name, contents in files.items():
            entry = tarfile.TarInfo(f"{PACKAGE}/{name}")
            entry.size, entry.mode = len(contents), 0o755 if name == "nekostream" else 0o644
            package.addfile(entry, io.BytesIO(contents))
    return output.getvalue()


def exercise(binary, scenario, columns, capture_directory=None):
    payload = archive()
    unknown = scenario == "unknown"
    broken = scenario == "checksum-failure"
    pipe = scenario in ("json", "pipe")

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path == "/latest":
                body = json.dumps({"tag_name": TAG, "name": "Updater UI fixture",
                    "published_at": "2026-11-30T10:00:00Z",
                    "body": "Tiến độ thực tế.\nNOTES_TAIL: xác minh gói.\n\u001b]0;UNSAFE_TITLE\u0007",
                    "assets": [] if scenario in ("unknown", "http-size") else [{"name": ASSET, "size": len(payload)}],
                    "draft": False, "prerelease": False}).encode()
            elif self.path.endswith(".sha256"):
                digest = "0" * 64 if broken else hashlib.sha256(payload).hexdigest()
                body = f"{digest}  {ASSET}\n".encode()
            elif self.path.endswith(ASSET):
                body = payload
            else:
                self.send_error(404)
                return
            self.send_response(200)
            if not (unknown and self.path.endswith(ASSET)):
                self.send_header("Content-Length", str(len(body)))
            self.send_header("Connection", "close")
            self.end_headers()
            try:
                for offset in range(0, len(body), 16384):
                    self.wfile.write(body[offset:offset + 16384])
                    self.wfile.flush()
                    if self.path.endswith(ASSET):
                        # The known-size run spans version, release name and
                        # two separate release-note pages at 2.4s per page.
                        # Narrow layouts also rotate byte counts and speed/ETA.
                        time.sleep(0.135 if scenario == "known" else 0.085 if unknown else 0.045)
            except (BrokenPipeError, ConnectionResetError):
                pass

        def log_message(self, *_args):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    child = terminal = None
    output = bytearray()
    try:
        with tempfile.TemporaryDirectory(prefix="nekostream-updater-ui-") as temporary:
            root = Path(temporary)
            data = root / "data"
            data.mkdir()
            settings, history = seed_user_database(data)
            launcher = root / "install/bin/nekostream"
            launcher.parent.mkdir(parents=True)
            previous_launcher = b"#!/bin/sh\n# Managed by the NekoStream installer.\nexit 0\n"
            launcher.write_bytes(previous_launcher)
            launcher.chmod(0o755)
            env = {key: value for key, value in os.environ.items()
                   if not key.startswith("NEKOSTREAM_") and key != "CI"}
            env.update({"TERM": "xterm-256color", "NO_COLOR": "1",
                        "NEKOSTREAM_UPDATE_API_URL": f"http://127.0.0.1:{server.server_port}/latest",
                        "NEKOSTREAM_RELEASE_BASE_URL": f"http://127.0.0.1:{server.server_port}/releases",
                        "NEKOSTREAM_INSTALL_DIR": str(root / "install"),
                        "NEKOSTREAM_BIN_DIR": str(root / "install/bin")})
            assert_unauthenticated(binary, data, env)
            args = [str(binary), "--data-dir", str(data), "update"]
            if scenario == "json":
                args.append("--json")
            if pipe:
                result = subprocess.run(args, env=env, stdin=subprocess.DEVNULL,
                                        capture_output=True, timeout=20)
                assert result.returncode == 0, result.stderr.decode(errors="replace")
                assert b"\x1b" not in result.stdout + result.stderr
                assert not result.stderr, result.stderr.decode(errors="replace")
                if scenario == "json":
                    value = json.loads(result.stdout)
                    assert value["data"]["updated"] is True
                    assert value["data"]["restarted"] is True
            else:
                child, terminal = pty.fork()
                if child == 0:
                    fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", 32, columns, 0, 0))
                    os.execve(str(binary), args, env)
                fcntl.ioctl(terminal, termios.TIOCSWINSZ, struct.pack("HHHH", 32, columns, 0, 0))
                deadline = time.monotonic() + 20
                status = None
                while time.monotonic() < deadline:
                    if select.select([terminal], [], [], 0.1)[0]:
                        try:
                            block = os.read(terminal, 65536)
                            if not block:
                                break
                            output.extend(block)
                        except OSError as error:
                            if error.errno != errno.EIO:
                                raise
                            break
                # PTY EOF can precede waitpid becoming ready by a scheduler
                # tick, especially immediately after the updater's exec().
                finished, status = os.waitpid(child, os.WNOHANG)
                reap_deadline = time.monotonic() + 2
                while not finished and time.monotonic() < reap_deadline:
                    time.sleep(0.01)
                    finished, status = os.waitpid(child, os.WNOHANG)
                assert finished, "updater did not exit within deadline"
                child = None
                text = output.decode(errors="replace")
                if capture_directory:
                    capture_directory.mkdir(parents=True, exist_ok=True)
                    (capture_directory / f"updater-{scenario}-{columns}.ansi").write_bytes(output)
                assert (os.waitstatus_to_exitcode(status) == 0) != broken, text
                frames = compact_frames(text, columns)
                rendered = "\n".join(line for frame in frames for line in frame)
                phase_sequence(frames, columns, broken)
                if columns >= 80:
                    assert "→ v9999.1.0" in rendered
                    assert "Updater UI fixture" in rendered
                if scenario == "known":
                    status_lines = "\n".join(frame[0] for frame in frames)
                    other_lines = "\n".join(line for frame in frames for line in frame[1:])
                    for message in ("→ v9999.1.0", "Updater UI fixture",
                                    "Tiến độ thực tế.", "NOTES_TAIL: xác minh gói."):
                        assert message in status_lines, f"status never rotated to {message!r}"
                        assert message not in other_lines, f"metadata escaped the status row: {message!r}"
                assert "UNSAFE_TITLE" not in text
                assert not re.search(r"\x1b\[[0-9;]*m", text), "NO_COLOR emitted SGR"
                assert "/s" in rendered and "còn" in rendered
                if unknown:
                    assert " / ?" in rendered
                    assert not re.search(r"\d+%", rendered)
                    assert any(" / ?" in frame[2] for frame in frames)
                    assert any("/s" in frame[2] and "còn" in frame[2] for frame in frames)
                else:
                    filled_progress(frames)
                if broken:
                    assert "SHA-256 không khớp" in text
                    assert not (root / "install/current").exists()
                    assert launcher.read_bytes() == previous_launcher
                else:
                    assert "fixture restarted" in text
                    assert (root / "install/current/nekostream").is_file()
            assert_user_database(data, settings, history)
            assert_unauthenticated(binary, data, env)
    finally:
        if child:
            os.kill(child, signal.SIGKILL)
            os.waitpid(child, 0)
        if terminal is not None:
            os.close(terminal)
        server.shutdown()
        server.server_close()
        worker.join()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--capture-directory", type=Path)
    args = parser.parse_args()
    for scenario, columns in [("known", 104), ("unknown", 40), ("http-size", 80), ("checksum-failure", 80), ("json", 80), ("pipe", 80)]:
        exercise(args.binary.resolve(), scenario, columns, args.capture_directory)
        print(f"updater UI: {scenario} ({columns} columns) passed")
