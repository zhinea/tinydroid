"""Verify ADB, networking, restarts and upgrades sequentially on one Apple Silicon device."""
import http.server
import os
from pathlib import Path
import shlex
import shutil
import socket
import subprocess as sp
import tempfile
import threading
import time

root = Path(__file__).resolve().parents[1]
os.chdir(root)
(root / 'target').mkdir(exist_ok=True)
out = Path(tempfile.mkdtemp(dir=root / 'target', prefix='mac-connect.'))
print(out, flush=True)
tools_adb = Path(os.getenv('TOOLS', str(Path.home() / 'tinydroid-tools'))) / 'platform-tools/adb'
sdk_adb = Path.home() / 'Library/Android/sdk/platform-tools/adb'
client = os.getenv('ADB') or shutil.which('adb') or (str(tools_adb) if tools_adb.exists() else str(sdk_adb))
binary = os.getenv('BIN', 'target/quick/tinydroid')
package = 'id.tinydroid.connect'


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path != '/probe':
            return self.send_error(404)
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b'connected\n')


def build(version):
    source = out / str(version)
    shutil.copytree('tests/mac-connect', source)
    manifest = source / 'AndroidManifest.xml'
    manifest.write_text(manifest.read_text().replace('versionCode="1"', f'versionCode="{version}"'))
    apk = source.with_suffix('.apk')
    sp.run(['bash', 'tests/apk.sh', source, apk], check=True)
    return apk


def visit(server, version, online, count):
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        port = str(sock.getsockname()[1])
    serial = '127.0.0.1:' + port
    def adb(*args):
        return sp.check_output([client, '-s', serial, *args], timeout=30, text=True).strip()

    args = [binary, '--sys', os.getenv('SYS', 'image'), '--data', out / 'data', '--adb', port,
            '--net' if online else '--offline', '--script', 'wait 90000', '--log', '3']
    with (out / 'host.log').open('a') as log, sp.Popen(args, stdout=log, stderr=log) as device:
        try:
            for _ in range(50):
                if device.poll() is not None:
                    raise RuntimeError('Device stopped')
                if sp.check_output([client, 'connect', serial], text=True, timeout=5).strip() == 'connected to ' + serial:
                    break
                time.sleep(.2)
            else:
                raise RuntimeError('ADB connection failed')
            if adb('get-state') != 'device':
                raise RuntimeError('ADB not ready')
            if online:
                result = adb('install', '-r', str(version))
                if 'Success' not in result:
                    raise RuntimeError(result)
                adb('reverse', 'tcp:18640', f'tcp:{server.server_port}')
            cmd = ['shell', 'am', 'start', '-W', '-n', package + '/.Connect', '--ei', 'port', str(server.server_port)]
            if online and os.getenv('HTTPS'):
                if not os.environ['HTTPS'].startswith('https://'):
                    raise ValueError('HTTPS must be an https:// URL')
                cmd.extend(['--es', 'https', shlex.quote(os.environ['HTTPS'])])
            print(adb(*cmd), flush=True)
            expected = f'verified version={version.stem} count={count} online={str(online).lower()}'
            for _ in range(80):
                lines = adb('logcat', '-d', '-s', 'ConnectTest:V', 'AndroidRuntime:E')
                if expected in lines or 'ConnectTest: failed' in lines or 'FATAL EXCEPTION' in lines:
                    break
                time.sleep(.2)
            if expected not in lines:
                raise RuntimeError(lines[-1800:] or 'No result')
            print(expected, flush=True)
            adb('shell', 'am', 'start', '-W', '-a', 'android.intent.action.MAIN', '-c', 'android.intent.category.HOME')
            if 'id.tinydroid.home' not in adb('shell', 'dumpsys', 'activity', 'activities'):
                raise RuntimeError('Home did not resume')
        finally:
            try:
                sp.run([client, 'disconnect', serial], timeout=5)
            except Exception:
                pass
            device.terminate()
            try:
                device.wait(timeout=10)
            except sp.TimeoutExpired:
                device.kill()
                device.wait(timeout=5)


first, second = build(1), build(2)
with http.server.HTTPServer(('127.0.0.1', 0), Handler) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    for count, (version, online) in enumerate([(first, True), (first, False), (second, True)], 1):
        visit(server, version, online, count)
    server.shutdown()
