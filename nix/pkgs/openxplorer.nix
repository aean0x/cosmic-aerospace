{
  lib,
  fetchFromGitHub,
  rustPlatform,
  patches ? [ ],
  pkg-config,
  wrapGAppsHook4,
  gtk4,
  glib,
  sqlite,
  libsoup_3,
  gst_all_1,
  gdk-pixbuf,
  pango,
  graphene,
}:

let
  src = fetchFromGitHub {
    owner = "AKolenda";
    repo = "openxplorer";
    rev = "2685e6924a860ab0a5a72b358715cd0f10fb7383";
    hash = "sha256-9AhorPmXICtnFZc0gfYL9ycZFj9WQVIO50JCaOCibpI=";
  };
in
rustPlatform.buildRustPackage {
  pname = "openxplorer-native";
  version = "2.1.10";
  inherit src patches;

  cargoRoot = "native";
  buildAndTestSubdir = "native";
  cargoHash = "sha256-tVYuf3Qe3NhYlBM3LKhPmG4pcdS/9P1aCeC1gZ87Fo4=";
  cargoBuildFlags = [
    "--package"
    "ox-app"
    "--bin"
    "openxplorer-native"
    "--package"
    "ox-core"
  ];

  nativeBuildInputs = [
    pkg-config
    glib
    wrapGAppsHook4
  ];

  buildInputs = [
    gtk4
    glib
    sqlite
    libsoup_3
    gst_all_1.gstreamer
    gst_all_1.gst-plugins-base
    gdk-pixbuf
    pango
    graphene
  ];

  OX_APP_ID = "io.winspace.Development";
  doCheck = false;

  postInstall = ''
    ln -s openxplorer-native "$out/bin/openxplorer"
    install -Dm644 /dev/stdin "$out/share/applications/io.winspace.Development.desktop" << 'EOF'
[Desktop Entry]
Type=Application
Name=OpenXplorer
GenericName=File Explorer
Keywords=File Explorer;file explorer;File Manager;files;folders;openxplorer;SMB;NAS;network;archives;
Comment=Windows-style native file manager for COSMIC Aerospace
Exec=openxplorer-native %U
TryExec=openxplorer-native
Icon=system-file-manager
Terminal=false
Categories=System;FileTools;FileManager;
MimeType=inode/directory;inode/mount-point;x-scheme-handler/smb;application/zip;application/x-zip;application/x-zip-compressed;
StartupNotify=true
StartupWMClass=io.winspace.Development
Actions=NewWindow;

[Desktop Action NewWindow]
Name=New window
Exec=openxplorer-native --new-window
EOF
  '';

  meta = with lib; {
    description = "OpenXplorer native GTK 4 file manager";
    homepage = "https://openxplorer.app";
    license = licenses.agpl3Only;
    mainProgram = "openxplorer-native";
    platforms = platforms.linux;
  };
}
