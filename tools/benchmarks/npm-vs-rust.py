#!/usr/bin/env python3
"""Compare installed Rust CLI with a built, unmodified legacy npm checkout.

Linux only (GNU time peak RSS). No npm-run/tsx wrappers or Internet requests.
See tools/benchmarks/README.md for setup and measurement boundaries.
"""
import argparse
import hashlib
import http.server
import json
import math
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import tempfile
import threading
import time

NPM_ADAPTER = r"""
const path = require('node:path');
const root = process.argv[2];
const { AnimeVietsubProvider } = require(path.join(root, 'dist/scrapers/providers/animevietsub.js'));
const provider = new AnimeVietsubProvider();
provider.baseUrl = process.argv[3];
(async () => {
  const data = process.argv[4] === 'home'
    ? await provider.getHomeCards('latest', 1)
    : await provider.getEpisodes('benchmark-a1');
  if (!Array.isArray(data) || !data.length) throw new Error('Empty provider output');
  console.log(JSON.stringify(data));
})().catch(e => { console.error(e); process.exitCode = 1; });
"""


def fixtures():
    cards = ''.join(
        f'<article class="TPostMv"><a href="/phim/benchmark-{i}-a{i}/">'
        f'<img src="/poster-{i}.jpg" alt="Benchmark Anime {i}">'
        f'<h2>Benchmark Anime {i}</h2></a><span class="mli-eps">TẬP {i}</span>'
        '</article>' for i in range(1, 49))
    episodes = ''.join(
        f'<li class="episode"><a class="episode-link" data-id="{1000+i}" '
        f'data-hash="hash-{i}" href="/phim/benchmark-a1/tap-{i:03}-{1000+i}.html" '
        f'title="Tập {i}">{i}</a></li>' for i in range(1, 501))
    return {
        '/danh-sach/phim-moi-cap-nhat/': ('<html><body>' + cards + '</body></html>').encode(),
        '/phim/benchmark-a1/xem-phim.html': (
            '<html><body><div class="list-episode"><ul>' + episodes +
            '</ul></div></body></html>').encode(),
    }


def summary(values):
    ordered = sorted(values)
    return {'median': statistics.median(values),
            'p95': ordered[math.ceil(0.95 * len(ordered)) - 1],
            'min': ordered[0], 'max': ordered[-1]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--rust-bin', type=Path, required=True)
    parser.add_argument('--npm-root', type=Path, required=True)
    parser.add_argument('--rust-commit', required=True)
    parser.add_argument('--npm-commit', required=True)
    parser.add_argument('--samples', type=int, default=50)
    parser.add_argument('--warmup', type=int, default=5)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    if args.samples < 1 or args.warmup < 1:
        parser.error('samples and warmup must be positive')
    rust = args.rust_bin.resolve(strict=True)
    npm = args.npm_root.resolve(strict=True)
    node = shutil.which('node')
    if not node or not Path('/usr/bin/time').is_file():
        parser.error('node and GNU /usr/bin/time are required')
    if not (npm / 'dist/index.js').is_file():
        parser.error('Build the legacy npm checkout first')
    bodies = fixtures()
    requests = []

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            requests.append(self.path)
            body = bodies.get(self.path, b'Unknown fixture route')
            self.send_response(200 if self.path in bodies else 404)
            self.send_header('Content-Type', 'text/html; charset=utf-8')
            self.send_header('Content-Length', str(len(body)))
            self.send_header('Connection', 'close')
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *_):
            pass

    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    base = f'http://127.0.0.1:{server.server_port}'
    rows = []
    try:
        with tempfile.TemporaryDirectory(prefix='nekostream-benchmark-') as tmp:
            tmp = Path(tmp)
            adapter = tmp / 'npm-provider.cjs'
            adapter.write_text(NPM_ADAPTER)
            env = dict(os.environ)
            for key in list(env):
                if key.startswith(('NEKOSTREAM_', 'RUST_ANYTHING_', 'npm_')) or key in {
                    'NODE_OPTIONS', 'NODE_PATH', 'FORCE_COLOR', 'HTTP_PROXY', 'HTTPS_PROXY',
                    'ALL_PROXY', 'http_proxy', 'https_proxy', 'all_proxy'}:
                    env.pop(key, None)
            env.update(HOME=str(tmp / 'home'), XDG_CONFIG_HOME=str(tmp / 'config'),
                       XDG_CACHE_HOME=str(tmp / 'cache'), NO_COLOR='1', TERM='dumb',
                       CI='true', NO_PROXY='127.0.0.1,localhost', no_proxy='127.0.0.1,localhost')
            Path(env['HOME']).mkdir()
            (tmp / 'data').mkdir()
            rust_base = [str(rust), '--data-dir', str(tmp / 'data'), '--base-url', base]
            tasks = [
                ('version', [node, str(npm / 'bin/nekostream.js'), '--version'],
                 [str(rust), '--version'], None, None),
                ('help', [node, str(npm / 'bin/nekostream.js'), '--help'],
                 [str(rust), '--help'], None, None),
                ('avs-home-48', [node, str(adapter), str(npm), base, 'home'],
                 rust_base + ['scrape', 'home', '--section', 'latest', '--json'], 48,
                 '/danh-sach/phim-moi-cap-nhat/'),
                ('avs-episodes-500', [node, str(adapter), str(npm), base, 'episodes'],
                 rust_base + ['episodes', 'benchmark-a1', '--json'], 500,
                 '/phim/benchmark-a1/xem-phim.html'),
            ]

            def run(command, rss=False):
                rss_path = tmp / 'rss.txt'
                wrapped = ['/usr/bin/time', '-f', '%M', '-o', str(rss_path), '--'] + command if rss else command
                start = time.perf_counter_ns()
                result = subprocess.run(wrapped, cwd=npm, env=env, input=b'',
                                        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=30)
                elapsed = (time.perf_counter_ns() - start) / 1e6
                if result.returncode:
                    raise RuntimeError(f'{command}: exit {result.returncode}: {result.stderr.decode()}')
                if result.stderr.strip():
                    raise RuntimeError(f'Unexpected stderr: {result.stderr.decode()}')
                return result.stdout.decode(), elapsed, float(rss_path.read_text()) / 1024 if rss else None

            for name, npm_cmd, rust_cmd, count, route in tasks:
                before = len(requests)
                first = {key: run(cmd)[0] for key, cmd in [('npm', npm_cmd), ('rust', rust_cmd)]}
                if count:
                    left = json.loads(first['npm'])
                    envelope = json.loads(first['rust'])
                    right = envelope['data']
                    if len(left) != count or len(right) != count or left != right:
                        (tmp / 'parity.json').write_text(json.dumps({'npm': left, 'rust': right}, ensure_ascii=False, indent=2))
                        raise RuntimeError(f'{name}: full parsed JSON parity failed; expected {count} items')
                    parity = 'full parsed JSON equality (object key order ignored)'
                elif name == 'version':
                    expected_npm = json.loads((npm / 'package.json').read_text())['version']
                    if first['npm'].strip() != f'nekostream v{expected_npm}' or not first['rust'].startswith('nekostream v'):
                        raise RuntimeError('Unexpected version banner')
                    parity = 'version banners validated; versions intentionally differ'
                else:
                    for text in first.values():
                        if not all(word in text for word in ['USAGE', '--help', '--version']):
                            raise RuntimeError('Incomplete help output')
                    parity = 'common help contract validated; supported flags differ'
                samples = {key: {'wall_ms': [], 'peak_rss_mib': []} for key in ['npm', 'rust']}
                commands = {'npm': npm_cmd, 'rust': rust_cmd}
                for _ in range(args.warmup):
                    for cmd in commands.values():
                        run(cmd)
                for i in range(args.samples):
                    order = ['npm', 'rust'] if i % 2 == 0 else ['rust', 'npm']
                    for key in order:
                        output, wall, _ = run(commands[key])
                        if output != first[key]:
                            raise RuntimeError(f'{name}: nondeterministic output from {key}')
                        samples[key]['wall_ms'].append(wall)
                # Measure memory in separate runs: GNU time wrapper excluded from latency.
                for i in range(args.samples):
                    order = ['rust', 'npm'] if i % 2 == 0 else ['npm', 'rust']
                    for key in order:
                        output, _, rss = run(commands[key], rss=True)
                        if output != first[key]:
                            raise RuntimeError(f'{name}: nondeterministic RSS run output')
                        samples[key]['peak_rss_mib'].append(rss)
                delta = requests[before:]
                expected_requests = (2 + args.warmup * 2 + args.samples * 4) if route else 0
                if len(delta) != expected_requests or any(path != route for path in delta):
                    raise RuntimeError(f'{name}: unexpected requests: {len(delta)}; expected {expected_requests}')
                row = {'task': name, 'count': count, 'parity': parity,
                       'commands': {'npm': npm_cmd, 'rust': rust_cmd},
                       'stdout_bytes': {key: len(value.encode()) for key, value in first.items()},
                       'http_requests': len(delta), 'samples': samples,
                       'summary': {key: {metric: summary(values) for metric, values in metrics.items()}
                                   for key, metrics in samples.items()}}
                row['median_speedup'] = row['summary']['npm']['wall_ms']['median'] / row['summary']['rust']['wall_ms']['median']
                rows.append(row)
                print(json.dumps({'task': name, 'summary': row['summary'], 'median_speedup': row['median_speedup']}), flush=True)
    finally:
        server.shutdown()
        server.server_close()
        worker.join()
    cpu = next((line.split(':', 1)[1].strip() for line in Path('/proc/cpuinfo').read_text().splitlines()
                if line.startswith('model name')), 'unknown')
    report = {
        'schema_version': 1, 'measured_at_utc': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
        'platform': platform.platform(), 'os': platform.freedesktop_os_release().get('PRETTY_NAME'),
        'cpu': cpu, 'logical_cpus': os.cpu_count(),
        'node_version': subprocess.check_output([node, '--version'], text=True).strip(),
        'rust_commit': args.rust_commit, 'npm_commit': args.npm_commit,
        'rust_binary_sha256': hashlib.sha256(rust.read_bytes()).hexdigest(),
        'script_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        'npm_lock_sha256': hashlib.sha256((npm / 'package-lock.json').read_bytes()).hexdigest(),
        'samples_per_implementation_task_metric': args.samples,
        'warmup_per_implementation_task': args.warmup,
        'method': {
            'latency': 'perf_counter_ns around fresh subprocess, stdin EOF, stdout/stderr captured; no shell or GNU time',
            'memory': 'GNU time %M (peak RSS KiB / 1024) in separate fresh subprocesses',
            'p95': 'nearest-rank ceil(0.95*n)',
            'order': 'alternating npm/Rust order per sample, serial processes',
            'cache': 'warm filesystem cache; fresh process and in-process provider cache per sample; same isolated HOME/data directory',
            'provider_boundary': 'npm compiled provider API adapter vs released Rust CLI --json, full startup + one localhost HTTP + parse + serialize + exit',
            'network': 'loopback fixture only, no live provider/browser/playback',
            'excluded': 'dependency installation, compilation, Electron/CEF launch and downloads; historical ranking benchmarks',
        },
        'fixtures': {path: {'bytes': len(body), 'sha256': hashlib.sha256(body).hexdigest()} for path, body in bodies.items()},
        'rows': rows,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
    print(f'Report: {args.output}', flush=True)


if __name__ == '__main__':
    main()
