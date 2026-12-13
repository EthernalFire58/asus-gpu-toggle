"""Builds dist/asus-gpu-toggle-<version>-linux-x64.tar.gz. Works on Windows and Linux.

Needs the Rust target: rustup target add x86_64-unknown-linux-musl
"""

import hashlib
import io
import os
import re
import subprocess
import tarfile
from pathlib import Path

root = Path(__file__).resolve().parent.parent
target = "x86_64-unknown-linux-musl"
cargo_home = os.environ.get("CARGO_HOME") or str(Path.home() / ".cargo")
out = Path(os.environ.get("CARGO_TARGET_DIR") or root / "target") / target / "release" / "asus-gpu-toggle"

env = dict(os.environ)
env["CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER"] = "rust-lld"
env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(
    [f"--remap-path-prefix={cargo_home}=cargo", f"--remap-path-prefix={root}=src"]
)
subprocess.run(["cargo", "build", "--release", "--locked", "--target", target], cwd=root, env=env, check=True)

version = re.search(r'^version = "(.+)"', (root / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
files = [(out, 0o755)]
files += [(f, 0o755 if f.suffix == ".sh" else 0o644) for f in sorted((root / "packaging" / "linux").iterdir())]
files += [(root / f, 0o644) for f in ("LICENSE", "README.md", "README.tr.md")]

archive = root / "dist" / f"asus-gpu-toggle-{version}-linux-x64.tar.gz"
archive.parent.mkdir(exist_ok=True)
with tarfile.open(archive, "w:gz") as tar:
    for path, mode in files:
        data = path.read_bytes()
        if path != out:
            data = data.replace(b"\r\n", b"\n")
        info = tarfile.TarInfo(f"asus-gpu-toggle/{path.name}")
        info.size, info.mode = len(data), mode
        tar.addfile(info, io.BytesIO(data))

digest = hashlib.sha256(archive.read_bytes()).hexdigest()
Path(f"{archive}.sha256").write_text(f"{digest}  {archive.name}\n", encoding="ascii", newline="\n")
print(archive.name, archive.stat().st_size, digest)
