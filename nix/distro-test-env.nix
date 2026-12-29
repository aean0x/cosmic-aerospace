{ pkgs }:
pkgs.mkShell {
  name = "distro-test-env";
  nativeBuildInputs = with pkgs; [
    qemu
    OVMF.fd
    xorriso
    mtools
    dosfstools
    openssh
    curl
    jq
    util-linux
    coreutils
    bash
    systemd
    just
    nfpm
    crun
    (python3.withPackages (ps: [ ps.pexpect ]))
  ];
  shellHook = ''
    export DISTRO_TEST_ENV=1
    export OVMF_CODE="${pkgs.OVMF.fd}/FV/OVMF_CODE.fd"
    export OVMF_VARS="${pkgs.OVMF.fd}/FV/OVMF_VARS.fd"
    export SYSTEMD_BOOT_EFI="${pkgs.systemd}/lib/systemd/boot/efi/systemd-bootx64.efi"
  '';
}
