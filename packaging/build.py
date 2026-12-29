#!/usr/bin/env python3
"""Build a distro package for one target: container compile, asset staging, nFPM."""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
import tomllib
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
VM_HOME = Path(os.environ.get("VM_HOME", Path.home() / "vm/aerospace-test"))
PACKAGE_DIR = VM_HOME / "packaging"
SOURCES = VM_HOME / "containers/sources"
CARGO = PACKAGE_DIR / "cargo"
DIST = PACKAGE_DIR / "dist"
PODMAN = REPO / "scripts/distro-install/podman.sh"
VERSION = "0.1.0"
TARGET_DIR = PACKAGE_DIR / "target"
WORK = PACKAGE_DIR / "work"
STAGE = PACKAGE_DIR / "stage"

UPSTREAM_REQUIRED = [
    "cosmic-comp", "cosmic-panel", "cosmic-workspaces", "cosmic-settings",
    "cosmic-files", "cosmic-files-applet", "cosmic-files-thumbnailer",
    "cosmic-applets", "cosmic-app-list", "cosmic-applet-a11y",
    "cosmic-applet-audio", "cosmic-applet-battery", "cosmic-applet-bluetooth",
    "cosmic-applet-input-sources", "cosmic-applet-minimize",
    "cosmic-applet-network", "cosmic-applet-notifications",
    "cosmic-applet-osk", "cosmic-applet-power", "cosmic-applet-status-area",
    "cosmic-applet-tiling", "cosmic-applet-time", "cosmic-applet-workspaces",
    "cosmic-panel-button", "openxplorer-native",
]


def log(msg: str) -> None:
    print(f"[{time.strftime('%H:%M:%S', time.gmtime())}] {msg}", flush=True)


def run(cmd, cwd=None, env=None, capture=False):
    log("run: " + " ".join(str(c) for c in cmd))
    if capture:
        return subprocess.run(cmd, cwd=cwd, env=env, check=True, text=True, capture_output=True).stdout
    subprocess.run(cmd, cwd=cwd, env=env, check=True)
    return None


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def ensure_sources(components: list[dict]) -> dict[str, str]:
    SOURCES.mkdir(parents=True, exist_ok=True)
    pins = json.loads((REPO / "packaging/sha256sums.json").read_text())
    verified = {}
    for comp in components:
        url = comp.get("source")
        if not url:
            continue
        name = comp["name"]
        expected = pins.get(name)
        if not expected:
            raise SystemExit(f"build: no committed sha256 pin for source {name}")
        dest = SOURCES / f"{name}.tar.gz"
        if not dest.is_file() or dest.stat().st_size == 0:
            tmp = dest.with_suffix(".part")
            log(f"fetch {url}")
            with urllib.request.urlopen(url) as r, open(tmp, "wb") as f:
                shutil.copyfileobj(r, f)
            tmp.replace(dest)
        actual = sha256(dest)
        if actual != expected:
            dest.unlink(missing_ok=True)
            raise SystemExit(f"build: sha256 mismatch for {name}: expected {expected}, got {actual}")
        verified[name] = actual
    return verified


def ensure_image(target: dict) -> None:
    image = target["container_image"]
    print_images = run([str(PODMAN), "images", "--format", "{{.Repository}}:{{.Tag}}"], capture=True)
    if image in print_images.splitlines():
        return
    build_script = REPO / "scripts/distro-install/container-build.sh"
    run([str(build_script), target["id"]])


def run_container_build(target: dict) -> None:
    env = os.environ.copy()
    env.update(CARGO_HOME="/cargo", CARGO_TARGET_DIR="/target", CARGO_INCREMENTAL="0")
    cmd = [
        str(PODMAN), "run", "--rm", "--network=host", "--cgroups=disabled",
        "-v", f"{REPO}:/repo:ro",
        "-v", f"{SOURCES}:/sources:ro",
        "-v", f"{CARGO}:/cargo",
        "-v", f"{TARGET_DIR}:/target",
        "-v", f"{WORK}:/work",
        "-e", "CARGO_HOME=/cargo", "-e", "CARGO_TARGET_DIR=/target",
        "-e", "CARGO_INCREMENTAL=0", "-e", "REPO=/repo",
        "-e", "SOURCES=/sources", "-e", "WORK=/work", "-e", "TMPDIR=/target/tmp",
        "-e", f"TARGET_ID={target['id']}",
        target["container_image"], "python3", "/repo/packaging/build_inside.py",
    ]
    run(cmd)


def remove_tree(path: Path) -> None:
    if not path.exists():
        return
    for root, dirs, files in os.walk(path):
        os.chmod(root, 0o755)
        for d in dirs:
            os.chmod(Path(root) / d, 0o755)
        for f in files:
            p = Path(root) / f
            if not p.is_symlink():
                os.chmod(p, 0o644)
    shutil.rmtree(path)


def copy_tree_deref(src: Path, dst: Path) -> None:
    if dst.exists():
        remove_tree(dst)
    shutil.copytree(src, dst, symlinks=True)
    for root, dirs, files in os.walk(dst):
        for name in list(dirs) + list(files):
            p = Path(root) / name
            if p.is_symlink():
                tgt = os.readlink(p)
                if tgt.startswith("/nix/store"):
                    real = p.resolve()
                    p.unlink()
                    if real.is_dir():
                        shutil.copytree(real, p, symlinks=False)
                    else:
                        shutil.copy2(real, p)
    for root, dirs, files in os.walk(dst):
        os.chmod(root, 0o755)
        for d in dirs:
            os.chmod(Path(root) / d, 0o755)
        for f in files:
            p = Path(root) / f
            if not p.is_symlink():
                os.chmod(p, 0o644)


def nix_build_outputs() -> tuple[Path, Path, Path]:
    out = run([
        "nix", "--extra-experimental-features", "nix-command flakes", "build",
        ".#aero-glass-assets", ".#atp-assets", ".#openxplorer", "--no-link", "--print-out-paths",
    ], capture=True)
    paths = {}
    for p in out.splitlines():
        p = p.strip()
        if not p:
            continue
        if "aerospace-glass-assets" in p:
            paths["glass"] = Path(p)
        elif "aerospace-atp-assets" in p:
            paths["atp"] = Path(p)
        elif "openxplorer-native" in p:
            paths["openxplorer"] = Path(p)
    missing = {"glass", "atp", "openxplorer"} - paths.keys()
    if missing:
        raise SystemExit(f"build: missing Nix outputs {sorted(missing)}: {out}")
    return paths["glass"], paths["atp"], paths["openxplorer"]


def bundle_adw_gtk3(stage: Path) -> None:
    css = stage / "usr/share/themes/Win7Aero/gtk-3.0/gtk.css"
    if not css.is_file():
        return
    m = re.search(r"file://(/nix/store/[^/\s\"')]+)/share/themes/adw-gtk3", css.read_text())
    if not m:
        return
    root = Path(m.group(1))
    for theme in ("adw-gtk3", "adw-gtk3-dark"):
        src = root / "share/themes" / theme
        if src.is_dir():
            copy_tree_deref(src, stage / "usr/share/aerospace/adw-gtk3" / theme)


def rewrite_store_paths(stage: Path) -> None:
    patterns = [
        (re.compile(r"file:///nix/store/[^/\"'\s]+/share/themes/"), "file:///usr/share/aerospace/adw-gtk3/"),
        (re.compile(r"file:///nix/store/[^/\"'\s]+/share/aerospace/"), "file:///usr/share/aerospace/"),
        (re.compile(r"/nix/store/[^/\"'\s]+/share/themes/"), "/usr/share/aerospace/adw-gtk3/"),
        (re.compile(r"/nix/store/[^/\"'\s]+/share/aerospace/"), "/usr/share/aerospace/"),
    ]
    asset_roots = [
        stage / "usr/share/aerospace",
        stage / "usr/share/themes",
        stage / "usr/share/icons",
        stage / "usr/share/sounds",
        stage / "usr/share/fonts",
    ]
    for base in [p for p in asset_roots if p.exists()]:
        for root, _, files in os.walk(base):
            for name in files:
                p = Path(root) / name
                if p.is_symlink() or not p.is_file():
                    continue
                data = p.read_bytes()
                if b"/nix/store" not in data:
                    continue
                try:
                    text = data.decode("utf-8")
                except UnicodeDecodeError:
                    continue
                for rx, repl in patterns:
                    text = rx.sub(repl, text)
                if "/nix/store" in text:
                    raise SystemExit(f"build: /nix/store reference remains in {p}")
                p.write_text(text, encoding="utf-8")


def stage_package(target: dict) -> None:
    if STAGE.exists():
        remove_tree(STAGE)
    STAGE.mkdir(parents=True)
    glass_out, atp_out, ox_out = nix_build_outputs()

    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = str(TARGET_DIR)
    run(["just", "--justfile", str(REPO / "justfile"),
         f"rootdir={STAGE}", "prefix=/usr/lib/aerospace", "install"], cwd=REPO, env=env)

    shutil.copytree(REPO / "packaging/rootfs", STAGE, dirs_exist_ok=True, symlinks=True)

    copy_tree_deref(glass_out / "share/aerospace", STAGE / "usr/share/aerospace")
    copy_tree_deref(glass_out / "share/themes/Win7Aero", STAGE / "usr/share/themes/Win7Aero")
    bundle_adw_gtk3(STAGE)
    for icon in ("Windows 7 Aero", "Win7OS-cursors"):
        copy_tree_deref(atp_out / "share/icons" / icon, STAGE / "usr/share/icons" / icon)
    for sound in (atp_out / "share/sounds").iterdir():
        if sound.is_dir():
            copy_tree_deref(sound, STAGE / "usr/share/sounds" / sound.name)
    fonts_dst = STAGE / "usr/share/fonts/truetype/aerospace"
    fonts_dst.mkdir(parents=True, exist_ok=True)
    for font in (atp_out / "share/fonts/truetype").glob("*"):
        shutil.copy2(font.resolve() if font.is_symlink() else font, fonts_dst / font.name)

    rel = TARGET_DIR / "release"
    bin_dst = STAGE / "usr/lib/aerospace/bin"
    bin_dst.mkdir(parents=True, exist_ok=True)
    missing = [b for b in UPSTREAM_REQUIRED if not (rel / b).is_file()]
    if missing:
        raise SystemExit(f"build: missing built upstream binaries: {missing}")
    for name in UPSTREAM_REQUIRED:
        shutil.copy2(rel / name, bin_dst / name)
        os.chmod(bin_dst / name, 0o755)
    for extra in rel.glob("cosmic-*"):
        if extra.is_file() and os.access(extra, os.X_OK) and not extra.name.endswith(".d"):
            if not (bin_dst / extra.name).exists():
                shutil.copy2(extra, bin_dst / extra.name)
                os.chmod(bin_dst / extra.name, 0o755)
    (bin_dst / "openxplorer").unlink(missing_ok=True)
    os.symlink("openxplorer-native", bin_dst / "openxplorer")

    appdir = STAGE / "usr/lib/aerospace/share/applications"
    appdir.mkdir(parents=True, exist_ok=True)
    ox_desc = ox_out / "share/applications/io.winspace.Development.desktop"
    if ox_desc.is_file():
        t = ox_desc.read_text()
        t = t.replace("Exec=openxplorer-native", "Exec=/usr/lib/aerospace/bin/openxplorer-native")
        t = t.replace("TryExec=openxplorer-native", "TryExec=/usr/lib/aerospace/bin/openxplorer-native")
        (appdir / "io.winspace.Development.desktop").write_text(t)
    (appdir / "com.system76.CosmicSettings.desktop").write_text(
        "[Desktop Entry]\nType=Application\nName=COSMIC Settings\nComment=Settings for the COSMIC desktop\n"
        "Exec=/usr/lib/aerospace/bin/cosmic-settings\nTryExec=/usr/lib/aerospace/bin/cosmic-settings\n"
        "Icon=preferences-system\nTerminal=false\nCategories=COSMIC;Settings;\nStartupNotify=true\n"
    )
    (appdir / "com.system76.CosmicFiles.desktop").write_text(
        "[Desktop Entry]\nType=Application\nName=COSMIC Files\nComment=Manage files and folders\n"
        "Exec=/usr/lib/aerospace/bin/cosmic-files %U\nTryExec=/usr/lib/aerospace/bin/cosmic-files\n"
        "Icon=system-file-manager\nTerminal=false\nCategories=System;FileTools;FileManager;\n"
        "MimeType=inode/directory;\nStartupNotify=true\n"
    )
    ws_desktop = WORK / "cosmic-workspaces-epoch/data/com.system76.CosmicWorkspaces.desktop"
    if ws_desktop.is_file():
        t = ws_desktop.read_text()
        t = re.sub(r"^Exec=.*cosmic-workspaces", "Exec=/usr/lib/aerospace/bin/cosmic-workspaces", t, flags=re.M)
        t = re.sub(r"^TryExec=cosmic-workspaces", "TryExec=/usr/lib/aerospace/bin/cosmic-workspaces", t, flags=re.M)
        (appdir / "com.system76.CosmicWorkspaces.desktop").write_text(t)
    dbus_dir = STAGE / "usr/lib/aerospace/share/dbus-1/services"
    dbus_dir.mkdir(parents=True, exist_ok=True)
    (dbus_dir / "com.system76.CosmicStatusNotifierWatcher.service").write_text(
        "[D-BUS Service]\nName=com.system76.CosmicStatusNotifierWatcher\n"
        "Exec=/usr/lib/aerospace/bin/cosmic-applet-status-area --status-notifier-watcher\n"
    )

    wants = STAGE / "usr/lib/systemd/user/cosmic-session.target.wants"
    wants.mkdir(parents=True, exist_ok=True)
    for unit in ("aerospace-qt-icon-theme.service", "aerospace-accent-sync.path",
                 "aerospace-flatpak-theme.service", "aerospace-alttab.service",
                 "aerospace-session-sounds.service"):
        link = wants / unit
        link.unlink(missing_ok=True)
        os.symlink(f"../{unit}", link)

    for p in (STAGE / "usr/lib/aerospace").rglob("*"):
        if p.is_file() and p.parent.name in ("bin", "libexec"):
            os.chmod(p, 0o755)

    rewrite_store_paths(STAGE)


PACKAGED_DIR_ROOTS = (
    "usr/lib/aerospace",
    "usr/share/aerospace",
    "usr/share/themes/Win7Aero",
    "usr/share/icons/Windows 7 Aero",
    "usr/share/icons/Win7OS-cursors",
    "usr/share/sounds/Windows 7",
    "usr/share/fonts/truetype/aerospace",
    "etc/xdg/aerospace",
)

def write_nfpm_config(target: dict, out_yaml: Path) -> None:
    contents = []
    for p in sorted(STAGE.rglob("*")):
        rel = str(p.relative_to(STAGE))
        rel_abs = "/" + rel
        if p.is_dir() and any(rel == root or rel.startswith(root + "/") for root in PACKAGED_DIR_ROOTS):
            contents.append({"src": str(p), "dst": rel_abs, "type": "dir"})
        elif p.is_symlink():
            contents.append({"src": os.readlink(p), "dst": rel_abs, "type": "symlink"})
        elif p.is_file():
            contents.append({"src": str(p), "dst": rel_abs})
    cfg = {
        "name": "cosmic-aerospace",
        "arch": target["package_arch"],
        "platform": "linux",
        "version": VERSION,
        "release": "1",
        "section": "x11",
        "priority": "optional",
        "maintainer": "aean <3682177+aean0x@users.noreply.github.com>",
        "description": "COSMIC Aerospace: Windows 7 Aero-evolved COSMIC desktop",
        "license": "GPL-3.0-only",
        "depends": target["runtime_deps"],
        "contents": contents,
    }
    lines = []
    for k, v in cfg.items():
        if k == "contents":
            continue
        if isinstance(v, list):
            lines.append(f"{k}:")
            for item in v:
                lines.append(f"  - {json.dumps(item)}")
        else:
            lines.append(f"{k}: {json.dumps(v)}")
    lines.append("contents:")
    for entry in contents:
        lines.append("  - src: " + json.dumps(entry["src"]))
        lines.append("    dst: " + json.dumps(entry["dst"]))
        if entry.get("type"):
            lines.append(f"    type: {entry['type']}")
    out_yaml.write_text("\n".join(lines) + "\n")


def package_it(target: dict) -> Path:
    DIST.mkdir(parents=True, exist_ok=True)
    yaml_path = DIST / f"nfpm-{target['id']}.yaml"
    write_nfpm_config(target, yaml_path)
    fmt = target["package_format"]
    arch = target["package_arch"]
    if fmt == "deb":
        name = f"cosmic-aerospace_{VERSION}_1_{arch}.deb"
    elif fmt == "archlinux":
        name = f"cosmic-aerospace-{VERSION}-1-{arch}.pkg.tar.zst"
    elif fmt == "rpm":
        name = f"cosmic-aerospace-{VERSION}-1.{target['id']}.{arch}.rpm"
    else:
        raise SystemExit(f"build: unsupported package format {fmt}")
    pkg = DIST / name
    pkg.unlink(missing_ok=True)
    run(["nfpm", "package", "--config", str(yaml_path), "--target", str(pkg), "--packager", fmt])
    return pkg


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("target", help="target id from packaging/targets/*.toml")
    ap.add_argument("--skip-build", action="store_true", help="reuse existing target/release binaries")
    args = ap.parse_args()
    target = tomllib.loads((REPO / "packaging/targets" / f"{args.target}.toml").read_text())
    patches = tomllib.loads((REPO / "packaging/patches.toml").read_text())
    global TARGET_DIR, WORK, STAGE
    TARGET_DIR = PACKAGE_DIR / f"target-{target['id']}"
    WORK = PACKAGE_DIR / f"work-{target['id']}"
    STAGE = PACKAGE_DIR / f"stage-{target['id']}"
    PACKAGE_DIR.mkdir(parents=True, exist_ok=True)
    for d in (CARGO, TARGET_DIR, WORK, STAGE, DIST):
        d.mkdir(parents=True, exist_ok=True)
    (TARGET_DIR / "tmp").mkdir(parents=True, exist_ok=True)
    sums = ensure_sources(patches["components"])
    ensure_image(target)
    if not args.skip_build:
        run_container_build(target)
    stage_package(target)
    pkg = package_it(target)
    prov = {
        "target": target["id"],
        "distro": target["distro"],
        "container_image": target["container_image"],
        "built_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "sources": sums,
        "package": str(pkg),
        "package_sha256": sha256(pkg),
    }
    (DIST / f"{target['id']}-provenance.json").write_text(json.dumps(prov, indent=2) + "\n")
    log(f"package: {pkg} ({pkg.stat().st_size} bytes)")
    print(pkg)


if __name__ == "__main__":
    main()
