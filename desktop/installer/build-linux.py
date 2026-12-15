"""Generate an offline installer and exercise installation in a private HOME."""
import base64
import hashlib
import os
from pathlib import Path
import shutil
import shlex
import subprocess
import tempfile
import tomllib

root = Path(__file__).resolve().parents[2]
out = root / "release"
archive = out / "nekostream-desktop-linux-x64.tar.gz"
installer = out / "nekostream-desktop-linux-x64-setup.run"
version = tomllib.loads((root / "desktop/Cargo.toml").read_text())["package"]["version"]


def digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


icon = base64.b64encode((root / "src/player/assets/icons/neko-256.png").read_bytes()).decode()
script = Path(__file__).with_name("linux.sh").read_text().rstrip() + "\n"
script = script.replace("@DIGEST@", digest(archive)).replace("@VERSION@", version).replace("@ICON@", icon)
bundle = out / "nekostream-desktop-linux-x64"
player = bundle / "player"
assert player.is_dir()
commands = []
for path in sorted(player.rglob("*"), reverse=True):
    name = shlex.quote(str(path.relative_to(bundle)))
    if path.is_dir():
        commands.append(f"rmdir -- {name} 2>/dev/null || true")
    else:
        commands.append(f"rm -f -- {name}")
script = script.replace("@PLAYER_FILES@", "\n".join(commands))
with installer.open("wb") as output, archive.open("rb") as payload:
    output.write(script.encode())
    shutil.copyfileobj(payload, output)
installer.chmod(0o755)
with tempfile.TemporaryDirectory(prefix="Desktop setup ") as temp:
    env = {**os.environ, "HOME": temp}
    subprocess.run(["sh", installer], env=env, check=True)
    dest = Path(temp) / ".local/share/nekostream-desktop"
    entry = dest.parent / "applications/nekostream-desktop.desktop"
    assert entry.exists() and (dest / "nekostream-desktop").is_file()
    subprocess.run(["sh", installer, "--uninstall"], env=env, check=True)
    assert not entry.exists() and not dest.exists()
Path(str(installer) + ".sha256").write_text(f"{digest(installer)}  {installer.name}\n")
