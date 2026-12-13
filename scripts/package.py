"""Builds the release archives in dist/, on Windows or Linux.

    python scripts/package.py linux      needs: rustup target add x86_64-unknown-linux-musl
    python scripts/package.py windows    on Windows only
"""

import hashlib
import io
import os
import re
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGETS = {"windows": "x86_64-pc-windows-msvc", "linux": "x86_64-unknown-linux-musl"}
VERSION = re.search(r'^version = "(.+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]


def build(system):
    target = TARGETS[system]
    cargo_home = os.environ.get("CARGO_HOME") or str(Path.home() / ".cargo")
    # Keeps local folder names out of the program.
    flags = [f"--remap-path-prefix={cargo_home}=cargo", f"--remap-path-prefix={ROOT}=src", "-Ctarget-feature=+crt-static"]
    env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags))
    env["CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER"] = "rust-lld"
    subprocess.run(["cargo", "build", "--release", "--locked", "--target", target], cwd=ROOT, env=env, check=True)
    out = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target") / target / "release"
    return out / ("asus-gpu-toggle.exe" if system == "windows" else "asus-gpu-toggle")


def package(system):
    program = build(system)
    files = [program, *(ROOT / f for f in ("LICENSE", "README.md", "README.tr.md"))]
    files += [ROOT / "install.ps1"] if system == "windows" else sorted((ROOT / "packaging" / "linux").iterdir())
    newline = b"\r\n" if system == "windows" else b"\n"
    contents = {}
    for f in files:
        data = f.read_bytes()
        contents[f.name] = data if f == program else data.replace(b"\r\n", b"\n").replace(b"\n", newline)

    (ROOT / "dist").mkdir(exist_ok=True)
    archive = ROOT / "dist" / f"asus-gpu-toggle-{VERSION}-{system}-x64{'.zip' if system == 'windows' else '.tar.gz'}"
    if system == "windows":
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
            for name, data in contents.items():
                z.writestr(f"asus-gpu-toggle/{name}", data)
    else:
        with tarfile.open(archive, "w:gz") as t:
            for name, data in contents.items():
                info = tarfile.TarInfo(f"asus-gpu-toggle/{name}")
                info.size = len(data)
                info.mode = 0o755 if name in (program.name, "install.sh") else 0o644
                t.addfile(info, io.BytesIO(data))

    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    Path(f"{archive}.sha256").write_text(f"{digest}  {archive.name}\n", encoding="ascii", newline="\n")
    print(digest, archive.name, archive.stat().st_size)


if __name__ == "__main__":
    if not sys.argv[1:] or not set(sys.argv[1:]) <= set(TARGETS):
        sys.exit(__doc__)
    for s in sys.argv[1:]:
        package(s)
