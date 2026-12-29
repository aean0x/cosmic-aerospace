#!/usr/bin/env python3
"""Build the Aerospace workspace and patched COSMIC components inside the target container."""
import glob
import os
import shutil
import subprocess
import tarfile
import time
import tomllib
from pathlib import Path

REPO = Path(os.environ.get("REPO", "/repo"))
SOURCES = Path(os.environ.get("SOURCES", "/sources"))
WORK = Path(os.environ.get("WORK", "/work"))
CARGO_HOME = Path(os.environ.get("CARGO_HOME", "/cargo"))

RECIPES = {
    "cosmic-comp": {"dir": "cosmic-comp", "cwd": "", "cmd": ["cargo", "build", "--release", "--locked", "--bin", "cosmic-comp"]},
    "cosmic-panel": {"dir": "cosmic-panel", "cwd": "", "cmd": ["cargo", "build", "--release", "--locked", "--bin", "cosmic-panel"]},
    "cosmic-workspaces-epoch": {"dir": "cosmic-workspaces-epoch", "cwd": "", "cmd": ["cargo", "build", "--release", "--locked", "--bin", "cosmic-workspaces"]},
    "cosmic-applets": {"dir": "cosmic-applets", "cwd": "", "cmd": ["cargo", "build", "--release", "--locked", "--workspace", "--bins"]},
    "cosmic-settings": {"dir": "cosmic-settings", "cwd": "", "cmd": ["cargo", "build", "--release", "--locked", "--bin", "cosmic-settings"]},
    "cosmic-files": {"dir": "cosmic-files", "cwd": "", "cmd": ["cargo", "build", "--release", "--locked", "--workspace", "--bins"]},
    "openxplorer": {"dir": "openxplorer", "cwd": "native", "cmd": ["cargo", "build", "--release", "--locked", "--package", "ox-app", "--bin", "openxplorer-native", "--package", "ox-core"]},
}


def log(msg: str) -> None:
    print(f"[{time.strftime('%H:%M:%S', time.gmtime())}] {msg}", flush=True)


def run(cmd, cwd=None, stdin=None):
    log("run: " + " ".join(str(c) for c in cmd))
    subprocess.run(cmd, cwd=cwd, stdin=stdin, check=True)


def extract(name: str) -> Path:
    dest = WORK / name
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    with tarfile.open(SOURCES / f"{name}.tar.gz", "r:gz") as tf:
        tf.extractall(dest, filter="tar")
    entries = list(dest.iterdir())
    if len(entries) == 1 and entries[0].is_dir():
        tmp = WORK / f".{name}.root"
        if tmp.exists():
            shutil.rmtree(tmp)
        entries[0].rename(tmp)
        dest.rmdir()
        tmp.rename(dest)
    return dest


def apply_file(dest: Path, path: Path) -> None:
    log(f"patch {path}")
    with open(path, "rb") as f:
        run(["patch", "-d", str(dest), "-p1", "-s", "--batch"], stdin=f)


def apply_direct(component: dict, dest: Path) -> None:
    target_id = os.environ.get("TARGET_ID", "")
    target_cfg = {}
    if target_id:
        target_cfg = tomllib.loads((REPO / "packaging/targets" / f"{target_id}.toml").read_text())
    for rel in target_cfg.get("component_patches", {}).get(component["name"], []):
        apply_file(dest, REPO / rel)
    for rel in component.get("patches", []):
        apply_file(dest, REPO / "patches" / rel)


def find_checkouts(project: str) -> list[Path]:
    return sorted(Path(p) for p in glob.glob(str(CARGO_HOME / "git" / "checkouts" / f"{project}-????????????????" / "*")))


def reset_checkout(checkout: Path) -> None:
    if (checkout / ".git").exists():
        subprocess.run(["git", "-C", str(checkout), "checkout", "--", "."], check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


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
                        run(["patch", "-d", str(target), "-p1", "-s", "--batch"], stdin=f)


def main() -> None:
    data = tomllib.loads((REPO / "packaging/patches.toml").read_text())
    components = data["components"]
    by_name = {c["name"]: c for c in components}

    # Extract and fetch everything first so vendored git checkouts exist before patching.
    for comp in components:
        name = comp["name"]
        if name == "aero-applets":
            continue
        if name not in RECIPES:
            raise SystemExit(f"build_inside: no recipe for component {name}")
        recipe = RECIPES[name]
        dest = extract(name)
        apply_direct(comp, dest)
        cwd = dest / recipe["cwd"] if recipe["cwd"] else dest
        run(["cargo", "fetch", "--locked"], cwd=cwd)
    # Our workspace also uses libcosmic; fetch before patching.
    run(["cargo", "fetch", "--locked"], cwd=REPO)

    apply_vendored_patches(components)

    for comp in components:
        name = comp["name"]
        if name == "aero-applets":
            continue
        recipe = RECIPES[name]
        cwd = WORK / recipe["dir"] / recipe["cwd"] if recipe["cwd"] else WORK / recipe["dir"]
        log(f"== build {name}")
        run(recipe["cmd"], cwd=cwd)

    log("== build aero-applets workspace")
    run(["just", "build"], cwd=REPO)
    log("ALL BUILT")


if __name__ == "__main__":
    main()
