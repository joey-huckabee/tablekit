"""Build the workspace from nothing but what each crate's package contains.

A crate that reads a file outside its own directory (a build script, `include_str!`) builds
in this repository and fails everywhere it is copied as a package: a vendored copy, a crates.io
download, a Python sdist. `cargo package --list` names what a package carries; this copies
exactly that for every member, plus the workspace manifest and lock, and builds the copy.
"""

import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GENERATED = {"Cargo.toml", "Cargo.toml.orig", "Cargo.lock", ".cargo_vcs_info.json"}


def cargo(*args: str, cwd: Path = ROOT) -> str:
    return subprocess.run(
        ["cargo", *args], cwd=cwd, check=True, capture_output=True, text=True
    ).stdout


def main() -> int:
    meta = json.loads(cargo("metadata", "--no-deps", "--locked", "--format-version", "1"))
    with tempfile.TemporaryDirectory() as tmp:
        copy = Path(tmp)
        for name in ("Cargo.toml", "Cargo.lock"):
            shutil.copy2(ROOT / name, copy / name)
        for package in meta["packages"]:
            crate = Path(package["manifest_path"]).parent
            dest = copy / crate.relative_to(ROOT)
            dest.mkdir(parents=True)
            # The original manifest: the packaged one has the workspace inheritance resolved.
            shutil.copy2(crate / "Cargo.toml", dest / "Cargo.toml")
            listed = cargo("package", "-p", package["name"], "--list", "--allow-dirty")
            for rel in listed.splitlines():
                if rel in GENERATED:
                    continue
                (dest / rel).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(crate / rel, dest / rel)
        target = ROOT / "target" / "package-check"
        result = subprocess.run(
            ["cargo", "build", "--locked", "--workspace", "--target-dir", str(target), *sys.argv[1:]],
            cwd=copy,
        )
    if result.returncode:
        print("check-packages: a crate does not build from its package contents", file=sys.stderr)
    return result.returncode


if __name__ == "__main__":
    sys.exit(main())
