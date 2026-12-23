{ pkgs }:

pkgs.mkShell {
  name = "aerospace-dev";

  nativeBuildInputs = with pkgs; [
    rustc
    cargo
    clippy
    rustfmt
    just
    pkg-config
    libcosmicAppHook
    git
    diffutils
    jq
    (python3.withPackages (ps: [ ps.pillow ]))
    glslang
    xvfb-run
  ];

  buildInputs = with pkgs; [
    libdisplay-info_0_3
    libgbm
    libinput
    pixman
    seatd
    udev
    systemdLibs
    dbus
    libxkbcommon
    wayland
    libGL
    mesa
    lsof
    xkeyboard_config
    libcanberra-gtk3
    pipewire
  ];

  RUST_BACKTRACE = "1";
  X11_BASE_RULES_XML = "${pkgs.xkeyboard_config}/share/X11/xkb/rules/base.xml";
  X11_EXTRA_RULES_XML = "${pkgs.xkeyboard_config}/share/X11/xkb/rules/base.extras.xml";
}
