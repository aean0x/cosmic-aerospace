#!/usr/bin/env python3
"""Compile the patched aerospace-src tree once inside the pinned release container."""
import glob
import os
import shutil
import subprocess
import time
import tomllib
from pathlib import Path

REPO = Path(os.environ.get("REPO", "/repo"))
SRC = Path(os.environ.get("SRC", "/src"))
WORK_ROOT = Path(os.environ.get("WORK", "/work"))
SOURCE_ROOT = WORK_ROOT / "src"
CARGO_HOME = Path(os.environ.get("CARGO_HOME", "/cargo"))
TARGET_DIR = Path(os.environ.get("CARGO_TARGET_DIR", "/target"))

RECIPES = {
    "cosmic-comp": {
        "src": "cosmic-comp",
        "cwd": "",
        "cmd": ["cargo", "build", "--release", "--locked", "--bin", "cosmic-comp"],
    },
    "cosmic-panel": {
        "src": "cosmic-panel",
        "cwd": "",
        "cmd": ["cargo", "build", "--release", "--locked", "--bin", "cosmic-panel"],
    },
    "cosmic-notifications": {
        "src": "cosmic-notifications",
        "cwd": "",
        "cmd": ["cargo", "build", "--release", "--locked", "--bin", "cosmic-notifications"],
    },
    "cosmic-workspaces-epoch": {
        "src": "cosmic-workspaces-epoch",
        "cwd": "",
        "cmd": ["cargo", "build", "--release", "--locked", "--bin", "cosmic-workspaces"],
    },
    "cosmic-applets": {
        "src": "cosmic-applets",
        "cwd": "",
        "cmd": ["cargo", "build", "--release", "--locked", "--workspace", "--bins"],
    },
    "cosmic-settings": {
        "src": "cosmic-settings",
        "cwd": "",
        "cmd": ["cargo", "build", "--release", "--locked", "--bin", "cosmic-settings"],
    },
    "cosmic-files": {
        "src": "cosmic-files",
        "cwd": "",
        "cmd": ["cargo", "build", "--release", "--locked", "--workspace", "--bins"],
    },
    "aero-applets": {
        "src": "aero-applets",
        "cwd": "",
        "cmd": ["cargo", "build", "--release", "--locked", "--bins"],
    },
    "openxplorer": {
        "src": "openxplorer",
        "cwd": "native",
        "cmd": [
            "cargo", "build", "--release", "--locked",
            "--package", "ox-app", "--bin", "openxplorer-native",
            "--package", "ox-core",
        ],
    },
}


def log(msg: str) -> None:
    print(f"[{time.strftime('%H:%M:%S', time.gmtime())}] {msg}", flush=True)


def run(cmd, cwd=None, stdin=None):
    log("run: " + " ".join(str(c) for c in cmd))
    subprocess.run(cmd, cwd=cwd, stdin=stdin, check=True)


def prepare_source() -> None:
    if SOURCE_ROOT.exists():
        shutil.rmtree(SOURCE_ROOT)
    log(f"copy {SRC} -> {SOURCE_ROOT}")
    shutil.copytree(SRC, SOURCE_ROOT, symlinks=True)
    subprocess.run(["chmod", "-R", "u+w", str(SOURCE_ROOT)], check=True)


def source_dir(component: dict) -> Path:
    recipe = RECIPES[component["name"]]
    path = SOURCE_ROOT / recipe["src"]
    if recipe["cwd"]:
        path = path / recipe["cwd"]
    if not path.is_dir():
        raise SystemExit(f"build_inside: missing source directory {path}")
    return path


def find_checkouts(project: str) -> list[Path]:
    return sorted(Path(p) for p in glob.glob(str(CARGO_HOME / "git" / "checkouts" / f"{project}-????????????????" / "*")))


def reset_checkout(checkout: Path) -> None:
    if (checkout / ".git").exists():
        subprocess.run(
            ["git", "-C", str(checkout), "checkout", "--", "."],
            check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )


def apply_vendored_patches(components: list[dict]) -> None:
    # Union all vendored patches per project, reset cached checkouts, apply once.
    by_project: dict[str, dict[str, list[str]]] = {}
    for comp in components:
        for item in comp.get("vendored", []):
            project = item["project"]
            subdir = item.get("subdir", "")
            by_project.setdefault(project, {}).setdefault(subdir, [])
            for rel in item.get("patches", []):
                if rel not in by_project[project][subdir]:
                    by_project[project][subdir].append(rel)
    for project, subdirs in by_project.items():
        checkouts = find_checkouts(project)
        if not checkouts:
            raise SystemExit(f"build_inside: no cargo checkout for {project}; cargo fetch did not run")
        for checkout in checkouts:
            log(f"patching vendored {project} at {checkout}")
            reset_checkout(checkout)
            for subdir, patches in subdirs.items():
                target = checkout / subdir if subdir else checkout
                if not target.is_dir():
                    continue
                if subdir:
                    reset_checkout(target)
                    for orig in target.rglob("*.orig"):
                        orig.unlink()
                for rel in patches:
                    path = REPO / "patches" / rel
                    log(f"  {project}/{subdir or '.'} <- {rel}")
                    with open(path, "rb") as f:
                        run(["patch", "-d", str(target), "-p1", "-s", "--batch", "--no-backup-if-mismatch"], stdin=f)


def main() -> None:
    data = tomllib.loads((REPO / "packaging/patches.toml").read_text())
    components = data["components"]
    cargo_home = CARGO_HOME
    if not cargo_home.is_dir():
        raise SystemExit(f"build_inside: CARGO_HOME {cargo_home} is not a directory")
    prepare_source()

    # Fetch every component first so vendored git checkouts exist before patching.
    for comp in components:
        name = comp["name"]
        if name not in RECIPES:
            raise SystemExit(f"build_inside: no recipe for component {name}")
        run(["cargo", "fetch", "--locked"], cwd=source_dir(comp))

    apply_vendored_patches(components)

    for comp in components:
        name = comp["name"]
        recipe = RECIPES[name]
        cwd = source_dir(comp)
        log(f"== build {name}")
        run(recipe["cmd"], cwd=cwd)

    log("== strip release binaries")
    release = TARGET_DIR / "release"
    for p in sorted(release.iterdir()):
        if not p.is_file() or p.is_symlink() or not os.access(p, os.X_OK):
            continue
        with open(p, "rb") as f:
            if f.read(4) != b"\x7fELF":
                continue
        log(f"strip {p.name}")
        run(["strip", "--strip-unneeded", str(p)])

    # Arch rolling ships libdisplay-info 0.4 (soname 4); Pop/Fedora/openSUSE
    # ship 0.3 (soname 3). Carry the 0.3 runtime library for cosmic-comp and
    # give that binary a private $ORIGIN/../lib RPATH so one portable build runs
    # on every supported family.
    libs_dir = TARGET_DIR / "aerospace-libs"
    libs_dir.mkdir(parents=True, exist_ok=True)
    ldd_out = subprocess.run(["ldd", str(release / "cosmic-comp")],
                             capture_output=True, text=True, check=True).stdout
    lib_path = None
    for line in ldd_out.splitlines():
        if "libdisplay-info.so.3 =>" in line:
            lib_path = Path(line.split("=>", 1)[1].strip().split()[0])
            break
    if lib_path is None or not lib_path.is_file():
        raise SystemExit(f"build_inside: could not resolve libdisplay-info.so.3: {ldd_out}")
    shutil.copy2(lib_path, libs_dir / "libdisplay-info.so.3")
    for p in sorted(release.iterdir()):
        if not p.is_file() or p.is_symlink() or not os.access(p, os.X_OK):
            continue
        with open(p, "rb") as f:
            if f.read(4) != b"\x7fELF":
                continue
        needed = subprocess.run(["patchelf", "--print-needed", str(p)],
                                capture_output=True, text=True, check=True).stdout.splitlines()
        if "libdisplay-info.so.3" in needed:
            log(f"set RPATH on {p.name}")
            run(["patchelf", "--set-rpath", "$ORIGIN/../lib", str(p)])

    log("ALL BUILT")


if __name__ == "__main__":
    main()
