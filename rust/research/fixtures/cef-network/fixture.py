#!/usr/bin/env python3
"""Build and run the Linux CEF network fixture against synthetic loopback pages."""
import argparse
import http.server
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import threading
import time

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
PORT = 39391
records = []


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_args):
        pass

    def do_GET(self):
        current = {
            "path": self.path,
            "host": self.headers.get("Host", ""),
            "authorization": self.headers.get("Authorization") == "Bearer synthetic-scope-test",
            "imported": "imported=yes" in self.headers.get("Cookie", ""),
            "http_only": "http_only=yes" in self.headers.get("Cookie", ""),
            "response_cookie": "response_cookie=live" in self.headers.get("Cookie", ""),
            "js_cookie": "js_cookie=fresh" in self.headers.get("Cookie", ""),
            "marker": self.headers.get("X-NekoStream-Internal-Document") is not None,
        }
        records.append(current)
        if self.path == "/redirect":
            self.send_response(302)
            self.send_header("Location", f"http://localhost:{PORT}/cross")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if self.path == "/top":
            body = """<!doctype html><script>
            document.cookie='js_cookie=fresh;Path=/';
            const seen=new Set();
            const finish=()=>{if(['same','cross','media','adblock'].every(key=>seen.has(key)))console.error('NETWORK_FIXTURE_PASS')};
            window.addEventListener('message',event=>{
              if(event.data&&event.data.kind){
                console.error('fixture-child '+event.data.kind+' '+event.data.pass);
                if(event.data.pass)seen.add(event.data.kind);
                finish();
              }
            });
            const advertisement=new Image();
            advertisement.onerror=()=>{seen.add('adblock');console.error('fixture-adblock blocked');finish()};
            advertisement.src='/banner-casino.gif';
            for(const src of ['/same','/redirect']){
              const iframe=document.createElement('iframe');iframe.src=src;document.documentElement.appendChild(iframe);
            }
            // This envelope is deliberately rejected before an upstream request.
            // Reading its error body exercises asynchronous Read, live browser
            // cookie enumeration, custom-scheme CORS and stream completion.
            fetch('nekostream-media://proxy?url=http%3A%2F%2F127.0.0.1%3A39391%2Fprivate')
              .then(async response=>response.status===400&&(await response.text())==='Invalid media URL')
              .then(pass=>{console.error('fixture-media '+pass);if(pass)seen.add('media');finish()})
              .catch(()=>console.error('fixture-media false'));
            </script>"""
        elif self.path == "/same":
            passed = (current["authorization"] and current["imported"]
                      and current["response_cookie"] and current["js_cookie"] and current["http_only"]
                      and not current["marker"])
            body = f"""<!doctype html><script>parent.postMessage({{kind:'same',
              pass:{str(passed).lower()}&&location.origin==='http://127.0.0.1:{PORT}'&&document.cookie.includes('imported=yes')&&!document.cookie.includes('http_only=yes')}},'*')</script>"""
        elif self.path == "/cross":
            passed = not current["authorization"] and not current["imported"] and not current["http_only"] and not current["marker"]
            body = f"""<!doctype html><script>parent.postMessage({{kind:'cross',
              pass:{str(passed).lower()}&&location.origin==='http://localhost:{PORT}'}},'*')</script>"""
        else:
            body = "not found"
        raw = body.encode()
        self.send_response(200 if self.path in ["/top", "/same", "/cross"] else 404)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(raw)))
        self.send_header("Content-Security-Policy", "default-src 'none'; script-src 'none'; frame-src 'none'")
        self.send_header("X-Frame-Options", "DENY")
        if self.path == "/top":
            self.send_header("Set-Cookie", "response_cookie=live; Path=/")
        self.end_headers()
        self.wfile.write(raw)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    cef = Path(os.environ["CEF_PATH"]).resolve()
    if not (cef / "libcef.so").is_file():
        raise SystemExit("CEF_PATH must point to the flattened Linux CEF bundle")
    env = dict(os.environ, CEF_PATH=str(cef), CARGO_TARGET_DIR=str(REPO / "target"),
               LD_LIBRARY_PATH=str(cef) + ":" + os.environ.get("LD_LIBRARY_PATH", ""))
    subprocess.run(["cargo", "build", "--offline", "--manifest-path", str(HERE / "Cargo.toml")],
                   env=env, cwd=REPO, check=True)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    with tempfile.TemporaryDirectory(prefix="neko-cef-network-fixture-") as temporary:
        log_path = Path(temporary) / "browser.log"
        profile = Path(temporary) / "profile"
        command = ["xvfb-run", "-a", str(REPO / "target/debug/cef-network-fixture"),
                   "--url", f"http://127.0.0.1:{PORT}/top", "--profile-dir", str(profile),
                   "--disable-gpu", "--no-sandbox"]
        with log_path.open("w+") as log:
            process = subprocess.Popen(command, env=env, stdout=log, stderr=log, start_new_session=True)
            deadline = time.monotonic() + 25
            while process.poll() is None and time.monotonic() < deadline:
                time.sleep(0.1)
            timed_out = process.poll() is None
            if timed_out:
                os.killpg(process.pid, signal.SIGTERM)
            try:
                code = process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                os.killpg(process.pid, signal.SIGKILL)
                code = process.wait()
            log.seek(0)
            output = log.read()[-14000:]
        server.shutdown()
        result = {
            "platform": "linux-x86_64",
            "cef_crate": "154.5.0+154.0.34",
            "sandbox": False,
            "fixture_only": True,
            "exit": code,
            "timed_out": timed_out,
            "passed": code == 0 and "NETWORK_FIXTURE_PASS" in output and all(not r["marker"] and r["path"] != "/banner-casino.gif" for r in records),
            "requests": records,
            "console": output,
            "limits": ["Synthetic loopback fixture; no live provider playback or codec acceptance", "Windows and sandboxed operation are not tested by this fixture"],
        }
        if args.report:
            args.report.parent.mkdir(parents=True, exist_ok=True)
            args.report.write_text(json.dumps(result, indent=2) + "\n")
        print(json.dumps(result, indent=2))
        return 0 if result["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
