#!/usr/bin/env python3
"""Install the Aerospace workspace applets using packaging/manifest.toml."""
import argparse
import os
import shutil
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--rootdir", default="")
    ap.add_argument("--prefix", default="/usr")
    ap.add_argument("--bin-dir", required=True)
    args = ap.parse_args()

    manifest = tomllib.loads((ROOT / "packaging/manifest.toml").read_text())
    dest_root = Path(args.rootdir) / args.prefix.lstrip("/")
    bin_dir = Path(args.bin_dir)
    for name in manifest["workspace"]["bins"]:
        src = bin_dir / name
        if not src.is_file():
            raise SystemExit(f"install: missing binary {src}")
        dst = dest_root / "bin" / name
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)
        os.chmod(dst, 0o755)
    for applet in manifest["applets"]:
        src = ROOT / applet["desktop"]
        if not src.is_file():
            raise SystemExit(f"install: missing desktop entry {src}")
        dst = dest_root / "share/applications" / f"{applet['id']}.desktop"
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)
        os.chmod(dst, 0o644)


if __name__ == "__main__":
    main()
