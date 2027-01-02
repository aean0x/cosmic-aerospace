#!/usr/bin/env python3
"""Stage the portable release tree and package it for each distro family."""
import argparse
import gzip
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TARGETS = REPO / "packaging/targets"
AERO_IDENTITY_PATH = REPO / "assets/config/aero-identity.json"

UPSTREAM_REQUIRED = [
    "cosmic-comp", "cosmic-panel", "cosmic-notifications", "cosmic-workspaces", "cosmic-settings",
    "cosmic-files", "cosmic-files-applet", "cosmic-files-thumbnailer",
    "cosmic-applets", "cosmic-app-list", "cosmic-applet-a11y",
    "cosmic-applet-audio", "cosmic-applet-battery", "cosmic-applet-bluetooth",
    "cosmic-applet-input-sources", "cosmic-applet-minimize",
    "cosmic-applet-network", "cosmic-applet-notifications",
    "cosmic-applet-osk", "cosmic-applet-power", "cosmic-applet-status-area",
    "cosmic-applet-tiling", "cosmic-applet-time", "cosmic-applet-workspaces",
    "cosmic-panel-button", "openxplorer-native",
]

PACKAGED_DIR_ROOTS = (
    "usr/lib/aerospace",
    "usr/share/aerospace",
    "usr/share/themes/Win7Aero",
    "usr/share/icons/Windows 7 Aero",
    "usr/share/icons/Win7OS-cursors",
    "usr/share/sounds/Windows 7",
    "usr/share/fonts/truetype/aerospace",
    "usr/share/glib-2.0/schemas",
    "etc/xdg/aerospace",
    "usr/share/doc/cosmic-aerospace",
)


def log(msg: str) -> None:
    print(f"[{time.strftime('%H:%M:%S', time.gmtime())}] {msg}", flush=True)


def run(cmd, cwd=None, capture=False):
    log("run: " + " ".join(str(c) for c in cmd))
    if capture:
        return subprocess.run(cmd, cwd=cwd, check=True, text=True, capture_output=True).stdout
    subprocess.run(cmd, cwd=cwd, check=True)
    return None


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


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
        os.chmod(root, 0o755)
    for root, dirs, files in os.walk(dst):
        for name in list(dirs) + list(files):
            p = Path(root) / name
            if p.is_symlink():
                tgt = os.readlink(p)
                if tgt.startswith("/nix/store"):
                    real = p.resolve()
                    if not real.exists():
                        continue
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


def nix_build_asset_outputs() -> tuple[Path, Path]:
    out = run([
        "nix", "--extra-experimental-features", "nix-command flakes", "build",
        ".#aero-glass-assets", ".#atp-assets", "--no-link", "--print-out-paths",
    ], cwd=REPO, capture=True)
    paths = {}
    for p in out.splitlines():
        p = p.strip()
        if not p:
            continue
        if "aerospace-glass-assets" in p:
            paths["glass"] = Path(p)
        elif "aerospace-atp-assets" in p:
            paths["atp"] = Path(p)
    missing = {"glass", "atp"} - paths.keys()
    if missing:
        raise SystemExit(f"build: missing Nix asset outputs {sorted(missing)}: {out}")
    return paths["glass"], paths["atp"]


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


def write_aero_gschema_override(stage: Path) -> None:
    identity = json.loads(AERO_IDENTITY_PATH.read_text(encoding="utf-8"))
    theme = identity["themeNames"]
    fonts = identity["fonts"]
    override = (
        "[org.gnome.desktop.interface:COSMIC]\n"
        f"icon-theme='{theme['icon']}'\n"
        f"font-name='{fonts['ui']} {fonts['uiSize']}'\n"
        f"document-font-name='{fonts['document']} {fonts['documentSize']}'\n"
        f"monospace-font-name='{fonts['mono']} {fonts['monoSize']}'\n"
        f"cursor-theme='{theme['cursor']}'\n"
        f"cursor-size={identity['cursorSize']}\n"
        f"gtk-theme='{theme['gtk']}'\n"
    )
    schema_dir = stage / "usr/share/glib-2.0/schemas"
    schema_dir.mkdir(parents=True, exist_ok=True)
    path = schema_dir / "zzzz-aerospace.gschema.override"
    path.write_text(override, encoding="utf-8")
    os.chmod(path, 0o644)
    env_dir = stage / "usr/lib/aerospace/share"
    env_dir.mkdir(parents=True, exist_ok=True)
    env = (
        "AERO_GTK_THEME='%s'\n" % theme['gtk']
        + "AERO_ICON_THEME='%s'\n" % theme['icon']
        + "AERO_CURSOR_THEME='%s'\n" % theme['cursor']
        + "AERO_CURSOR_SIZE=%s\n" % identity['cursorSize']
        + "AERO_FONT_NAME='%s %s'\n" % (fonts['ui'], fonts['uiSize'])
    )
    (env_dir / "aero-identity.env").write_text(env, encoding="utf-8")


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


def stage_release(src_root: Path, bin_dir: Path, stage: Path, version: str, libs_dir: Path | None = None) -> None:
    """Build the complete root tree from aerospace-src binaries and Nix assets."""
    if stage.exists():
        remove_tree(stage)
    stage.mkdir(parents=True)
    glass_out, atp_out = nix_build_asset_outputs()

    run([
        sys.executable, str(REPO / "packaging/install_workspace.py"),
        "--rootdir", str(stage), "--prefix", "/usr/lib/aerospace", "--bin-dir", str(bin_dir),
    ], cwd=REPO)

    shutil.copytree(REPO / "packaging/rootfs", stage, dirs_exist_ok=True, symlinks=True)
    write_aero_gschema_override(stage)
    libexec_dst = stage / "usr/lib/aerospace/libexec"
    libexec_dst.mkdir(parents=True, exist_ok=True)
    shutil.copy2(REPO / "scripts/qt-aero-accent.awk", libexec_dst / "qt-aero-accent.awk")
    os.chmod(libexec_dst / "qt-aero-accent.awk", 0o644)

    if libs_dir is not None:
        if not (libs_dir / "libdisplay-info.so.3").is_file():
            raise SystemExit(f"build: missing bundled libdisplay-info.so.3 in {libs_dir}")
        dst_lib = stage / "usr/lib/aerospace/lib"
        dst_lib.mkdir(parents=True, exist_ok=True)
        for lib in libs_dir.iterdir():
            if lib.is_file():
                shutil.copy2(lib, dst_lib / lib.name)
                # Keep tarballs/debs/Arch at 0644 (Debian lintian); rpm config
                # overrides this to 0755 (Fedora/openSUSE rpmlint).
                os.chmod(dst_lib / lib.name, 0o644)

    copy_tree_deref(glass_out / "share/aerospace", stage / "usr/share/aerospace")
    copy_tree_deref(glass_out / "share/themes/Win7Aero", stage / "usr/share/themes/Win7Aero")
    bundle_adw_gtk3(stage)
    for icon in ("Windows 7 Aero", "Win7OS-cursors"):
        copy_tree_deref(atp_out / "share/icons" / icon, stage / "usr/share/icons" / icon)
    for sound in (atp_out / "share/sounds").iterdir():
        if sound.is_dir():
            copy_tree_deref(sound, stage / "usr/share/sounds" / sound.name)
    fonts_dst = stage / "usr/share/fonts/truetype/aerospace"
    fonts_dst.mkdir(parents=True, exist_ok=True)
    for font in (atp_out / "share/fonts/truetype").glob("*"):
        dst_font = fonts_dst / font.name
        shutil.copy2(font.resolve() if font.is_symlink() else font, dst_font)
        os.chmod(dst_font, 0o644)

    rel = bin_dir
    bin_dst = stage / "usr/lib/aerospace/bin"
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

    appdir = stage / "usr/lib/aerospace/share/applications"
    appdir.mkdir(parents=True, exist_ok=True)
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
    ws_desktop = src_root / "cosmic-workspaces-epoch/data/com.system76.CosmicWorkspaces.desktop"
    if not ws_desktop.is_file():
        raise SystemExit(f"build: missing workspace desktop entry at {ws_desktop}")
    t = ws_desktop.read_text()
    t = re.sub(r"^Exec=.*cosmic-workspaces", "Exec=/usr/lib/aerospace/bin/cosmic-workspaces", t, flags=re.M)
    t = re.sub(r"^TryExec=cosmic-workspaces", "TryExec=/usr/lib/aerospace/bin/cosmic-workspaces", t, flags=re.M)
    (appdir / "com.system76.CosmicWorkspaces.desktop").write_text(t)

    dbus_dir = stage / "usr/lib/aerospace/share/dbus-1/services"
    dbus_dir.mkdir(parents=True, exist_ok=True)
    (dbus_dir / "com.system76.CosmicStatusNotifierWatcher.service").write_text(
        "[D-BUS Service]\nName=com.system76.CosmicStatusNotifierWatcher\n"
        "Exec=/usr/lib/aerospace/bin/cosmic-applet-status-area --status-notifier-watcher\n"
    )

    wants = stage / "usr/lib/systemd/user/cosmic-session.target.wants"
    wants.mkdir(parents=True, exist_ok=True)
    for unit in ("aerospace-qt-icon-theme.service", "aerospace-accent-sync.path",
                 "aerospace-flatpak-theme.service", "aerospace-alttab.service",
                 "aerospace-session-sounds.service"):
        link = wants / unit
        link.unlink(missing_ok=True)
        os.symlink(f"../{unit}", link)

    doc_dir = stage / "usr/share/doc/cosmic-aerospace"
    doc_dir.mkdir(parents=True, exist_ok=True)
    stamp = time.strftime("%a, %d %b %Y %H:%M:%S +0000", time.gmtime())
    changelog = (
        f"cosmic-aerospace ({version}-1) unstable; urgency=medium\n\n"
        "  * Release package from the portable COSMIC Aerospace build.\n\n"
        f" -- aean <3682177+aean0x@users.noreply.github.com>  {stamp}\n"
    )
    (doc_dir / "changelog.Debian.gz").write_bytes(gzip.compress(changelog.encode(), mtime=0))

    rewrite_store_paths(stage)


def write_nfpm_config(target: dict, stage: Path, out_yaml: Path, version: str) -> None:
    contents = []
    for p in sorted(stage.rglob("*")):
        rel = str(p.relative_to(stage))
        rel_abs = "/" + rel
        if p.is_dir() and any(rel == root or rel.startswith(root + "/") for root in PACKAGED_DIR_ROOTS):
            contents.append({"src": str(p), "dst": rel_abs, "type": "dir"})
        elif p.is_symlink():
            contents.append({"src": os.readlink(p), "dst": rel_abs, "type": "symlink"})
        elif p.is_file():
            entry = {"src": str(p), "dst": rel_abs}
            if rel.startswith("etc/"):
                entry["type"] = "config"
            # Fedora/openSUSE rpmlint requires shared libraries to be executable,
            # while Debian lintian rejects executable shared libraries. Keep the
            # tarball/deb/Arch mode 0644 and set 0755 only for rpm.
            if (target["package_format"] == "rpm"
                    and rel.startswith("usr/lib/aerospace/lib/")):
                entry["file_info"] = {"mode": "0o755"}
            contents.append(entry)
    cfg = {
        "name": "cosmic-aerospace",
        "arch": target["package_arch"],
        "platform": "linux",
        "version": version,
        "release": "1",
        "section": "x11",
        "priority": "optional",
        "maintainer": "aean <3682177+aean0x@users.noreply.github.com>",
        "description": "COSMIC Aerospace: Windows 7 Aero-evolved COSMIC desktop\n Aero glass, frames, Superbar and Start menu for System76 COSMIC",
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
        if entry.get("file_info"):
            lines.append("    file_info:")
            for fk, fv in entry["file_info"].items():
                lines.append(f"      {fk}: {fv}")
    out_yaml.write_text("\n".join(lines) + "\n")


def package_name(target: dict, version: str) -> str:
    fmt = target["package_format"]
    arch = target["package_arch"]
    if fmt == "deb":
        return f"cosmic-aerospace_{version}_1_{arch}.deb"
    if fmt == "archlinux":
        return f"cosmic-aerospace-{version}-1-{arch}.pkg.tar.zst"
    if fmt == "rpm":
        return f"cosmic-aerospace-{version}-1.{target['id']}.{arch}.rpm"
    raise SystemExit(f"build: unsupported package format {fmt}")


def package_target(target: dict, stage: Path, out_dir: Path, version: str) -> Path:
    out_dir.mkdir(parents=True, exist_ok=True)
    yaml_path = out_dir / f"nfpm-{target['id']}.yaml"
    write_nfpm_config(target, stage, yaml_path, version)
    pkg = out_dir / package_name(target, version)
    pkg.unlink(missing_ok=True)
    run(["nfpm", "package", "--config", str(yaml_path), "--target", str(pkg),
         "--packager", target["package_format"]])
    return pkg


def load_manifest(path: Path) -> dict:
    manifest = json.loads(path.read_text())
    for key in ("version", "cosmic_version", "source_commit",
                "aerospace_src_nar_hash", "aerospace_src_nar_hash_nix32",
                "tarball", "sha256"):
        if key not in manifest:
            raise SystemExit(f"build: manifest {path} missing {key}")
    if manifest["aerospace_src_nar_hash_nix32"] not in manifest["tarball"]:
        raise SystemExit(
            f"build: manifest tarball {manifest['tarball']} is not keyed by "
            f"aerospace-src NAR hash {manifest['aerospace_src_nar_hash_nix32']}")
    return manifest


def verify_tarball(manifest: dict, tarball: Path) -> None:
    if not tarball.is_file():
        raise SystemExit(f"build: missing tarball {tarball}")
    if tarball.name != manifest["tarball"]:
        raise SystemExit(f"build: tarball name {tarball.name} does not match manifest {manifest['tarball']}")
    actual = sha256(tarball)
    if actual != manifest["sha256"]:
        raise SystemExit(f"build: sha256 mismatch for {tarball.name}: expected {manifest['sha256']}, got {actual}")


def extract_tarball(tarball: Path, dest: Path) -> None:
    dest.mkdir(parents=True, exist_ok=True)
    zstd = subprocess.Popen(["zstd", "-dc", str(tarball)], stdout=subprocess.PIPE)
    try:
        subprocess.run(["tar", "-xf", "-", "-C", str(dest)], stdin=zstd.stdout, check=True)
    finally:
        if zstd.stdout:
            zstd.stdout.close()
        rc = zstd.wait()
    if rc != 0:
        raise SystemExit(f"build: zstd failed with exit code {rc}")


def load_target(target_id: str) -> dict:
    path = TARGETS / f"{target_id}.toml"
    if not path.is_file():
        raise SystemExit(f"build: unknown target {target_id} ({path})")
    return tomllib.loads(path.read_text())


def cmd_package(args: argparse.Namespace) -> None:
    manifest = load_manifest(Path(args.manifest))
    tarball = Path(args.tarball)
    verify_tarball(manifest, tarball)
    target = load_target(args.target)
    with tempfile.TemporaryDirectory(prefix="aerospace-stage-") as td:
        extract_tarball(tarball, Path(td))
        pkg = package_target(target, Path(td), Path(args.out), manifest["version"])
    print(pkg)


def cmd_package_all(args: argparse.Namespace) -> None:
    manifest = load_manifest(Path(args.manifest))
    tarball = Path(args.tarball)
    verify_tarball(manifest, tarball)
    targets = [tomllib.loads(p.read_text()) for p in sorted(TARGETS.glob("*.toml"))]
    with tempfile.TemporaryDirectory(prefix="aerospace-stage-") as td:
        extract_tarball(tarball, Path(td))
        for target in targets:
            pkg = package_target(target, Path(td), Path(args.out), manifest["version"])
            print(pkg)


def main() -> None:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="command", required=True)

    stage = sub.add_parser("stage", help="stage release tree from built binaries")
    stage.add_argument("--src", required=True, help="aerospace-src output path")
    stage.add_argument("--bin-dir", required=True, help="cargo release binary directory")
    stage.add_argument("--stage", required=True, help="destination root tree")
    stage.add_argument("--version", required=True, help="package version for generated docs")
    stage.add_argument("--libs", default="", help="bundled runtime libraries directory")
    stage.set_defaults(func=lambda a: stage_release(
        Path(a.src), Path(a.bin_dir), Path(a.stage), a.version,
        Path(a.libs) if a.libs else None))

    pkg = sub.add_parser("package", help="package one family from a verified release tarball")
    pkg.add_argument("--manifest", required=True)
    pkg.add_argument("--tarball", required=True)
    pkg.add_argument("--target", required=True)
    pkg.add_argument("--out", required=True)
    pkg.set_defaults(func=cmd_package)

    allp = sub.add_parser("package-all", help="package every family from a verified release tarball")
    allp.add_argument("--manifest", required=True)
    allp.add_argument("--tarball", required=True)
    allp.add_argument("--out", required=True)
    allp.set_defaults(func=cmd_package_all)

    args = ap.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
