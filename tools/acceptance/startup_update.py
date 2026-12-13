#!/usr/bin/env python3
"""Regression checks for startup update prompts in a real Unix terminal."""
import argparse
import errno
import fcntl
import http.server
import json
import os
from pathlib import Path
import pty
import select
import signal
import struct
import subprocess
import tempfile
import termios
import threading
import time


def exercise(binary, current, scenario):
    requests = []
    newer = scenario not in ("current", "offline")

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            requests.append(self.path)
            # Complete after the old implementation has entered its menu.
            time.sleep(0.25)
            status = 503 if scenario == "offline" else 200
            if self.path == "/latest":
                body = json.dumps({"tag_name": "v9999.1.0" if newer else current,
                                   "draft": False, "prerelease": False}).encode()
            else:
                status, body = 404, b"no fixture asset"
            self.send_response(status)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *_args):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    child = terminal = None
    output = bytearray()

    def wait_for(text):
        start = len(output)
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline:
            if text.encode() in output[start:]:
                return
            if select.select([terminal], [], [], 0.1)[0]:
                try:
                    block = os.read(terminal, 65536)
                except OSError as error:
                    if error.errno != errno.EIO:
                        raise
                    break
                if not block:
                    break
                output.extend(block)
        raise AssertionError(f"{scenario}: missing {text!r}\n{output.decode(errors='replace')}")

    def dismiss_cleanup_notice():
        # The legacy JSON fixtures are imported into SQLite on first startup,
        # which schedules the one-time-per-run cleanup notice before home.
        wait_for("Enter quay lại")
        notice = output.rsplit(b"\x1b[2J", 1)[-1]
        assert "Thông báo sau cập nhật".encode() in notice
        assert "lần 1/5".encode() in notice
        assert "Đăng nhập, cookie, lịch sử".encode() in notice
        os.write(terminal, b"\r")

    try:
        with tempfile.TemporaryDirectory(prefix="nekostream-startup-update-") as temporary:
            data = Path(temporary)
            endpoint = f"http://127.0.0.1:{server.server_port}/latest"
            # Even a fresh, matching 'no update' cache must not hide a release.
            (data / "rust-update-cache.json").write_text(json.dumps({
                "currentVersion": current.lstrip("v"), "latestVersion": current,
                "available": False, "source": endpoint,
                "checkedAt": int(time.time() * 1000)}))
            (data / "settings.json").write_text('{"discordRpcEnabled":false}')
            env = {key: value for key, value in os.environ.items()
                   if not key.startswith("NEKOSTREAM_")}
            env.update({"TERM": "xterm-256color", "NO_COLOR": "1",
                        "NEKOSTREAM_UPDATE_API_URL": endpoint,
                        "NEKOSTREAM_INSTALL_DIR": str(data / "install"),
                        "NEKOSTREAM_BIN_DIR": str(data / "install/bin"),
                        "NEKOSTREAM_RELEASE_BASE_URL": endpoint.removesuffix("/latest")})
            child, terminal = pty.fork()
            if child == 0:
                os.execve(str(binary), [str(binary), "--provider", "anime47",
                                       "--data-dir", str(data)], env)
            fcntl.ioctl(terminal, termios.TIOCSWINSZ, struct.pack("HHHH", 50, 120, 0, 0))
            if newer:
                wait_for("Có bản cập nhật v9999.1.0")
                assert "Cập nhật ngay".encode() in output
                assert "Để sau".encode() in output
                if scenario == "accept":
                    os.write(terminal, b"\r")
                    dismiss_cleanup_notice()
                    # Wait for the error panel's footer before acknowledging it.
                    # The inline updater can print the same error earlier.
                    wait_for("Enter quay lại")
                    error_panel = output.rsplit(b"\x1b[2J", 1)[-1]
                    assert "Không hoàn tất thao tác".encode() in error_panel
                    assert "update: không tải được release asset".encode() in error_panel
                    assert any(path.startswith("/download/") for path in requests)
                    os.write(terminal, b"\r")
                else:
                    os.write(terminal, b"2\r" if scenario == "later" else b"\x1b")
                    dismiss_cleanup_notice()
            else:
                # Current/offline fixtures still migrate settings.json, so
                # verify the same notice without weakening the home assertions.
                dismiss_cleanup_notice()
            wait_for("Trang chủ")
            # A number key redraws the selected prompt before Enter. Inspect
            # only the final screen, after the terminal's clear-all sequence.
            home = output.rsplit(b"\x1b[2J", 1)[-1]
            if newer:
                assert "Có bản cập nhật v9999.1.0".encode() in home
            else:
                assert "Có bản cập nhật".encode() not in home
            assert "Cập nhật ngay".encode() not in home
            if scenario == "offline":
                assert "Chưa kiểm tra được cập nhật".encode() in output
            if scenario != "accept":
                assert requests == ["/latest"], requests
            os.write(terminal, b"\x1b")
            deadline = time.monotonic() + 5
            while time.monotonic() < deadline:
                finished, status = os.waitpid(child, os.WNOHANG)
                if finished:
                    child = None
                    assert os.waitstatus_to_exitcode(status) == 0
                    break
                time.sleep(0.02)
            assert child is None, "CLI did not exit after cancelling home"
    finally:
        if child:
            os.kill(child, signal.SIGKILL)
            os.waitpid(child, 0)
        if terminal is not None:
            os.close(terminal)
        server.shutdown()
        server.server_close()
        thread.join()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    args = parser.parse_args()
    binary = args.binary.resolve()
    current = subprocess.check_output([binary, "--version"], text=True).strip().split()[-1]
    for scenario in ("later", "escape", "accept", "current", "offline"):
        exercise(binary, current, scenario)
        print(f"startup update: {scenario} passed")
