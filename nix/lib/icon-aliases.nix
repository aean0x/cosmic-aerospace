# Cross-framework icon-name aliases -> Windows 7 Aero art (grouped by target).
# Sources: Freedesktop Icon Naming Spec 0.8.90, icon-naming-utils legacy-icon-mapping.xml,
# and non-symbolic names shipped by Adwaita, GNOME, MATE, Breeze, Cosmic and hicolor.
# Monochrome *-symbolic function/menu icons are deliberately never aliased.
let
  startDistros = [ "antergos" "archlinux" "debian" "elementary" "fedora" "kubuntu" "linux-mint" "lubuntu" "mageia" "manjaro" "opensuse" "pop-os" "slackware" "solus" "ubuntu" "ubuntu-gnome" "ubuntu-mate" "xubuntu" ];
  prefix = p: map (s: "${p}${s}");
in
{
  # Windows 7 SVG source icons dropped by curation and copied back for devices/archives.
  restore = [
    "devices/media-flash-memory-stick" "devices/media-flash-sd-mmc" "devices/media-flash-smart-media"
    "devices/media-flash" "devices/media-floppy" "devices/media-optical-audio"
    "devices/media-optical-blue-ray" "devices/media-optical-blueray-audio" "devices/media-optical-blueray-video"
    "devices/media-optical-blueray" "devices/media-optical-data" "devices/media-optical-dvd-audio"
    "devices/media-optical-dvd-video" "devices/media-optical-dvd" "devices/media-optical-mixed-cd"
    "devices/media-optical-recordable" "devices/media-optical-umount" "devices/media-optical-video"
    "devices/media-optical" "devices/media-removable-usb-wlan" "devices/media-write-cd"
    "devices/media-write-dvd" "actions/archive-extract" "actions/archive-insert"
    "actions/archive-insert-directory" "actions/archive-remove" "actions/document-open-folder"
  ];
  aliases = {
    places = {
      "places/folder-black.svg" = [ "folder_color_black" ];
      "places/folder-blue.svg" = [ "folder_color_blue" ];
      "places/folder-bookmark.svg" = [ "user-bookmarks" ];
      "places/folder-brown.svg" = [ "folder_color_brown" ];
      "places/folder-green.svg" = [ "folder_color_green" ];
      "places/folder-grey.svg" = [ "folder_color_grey" ];
      "places/folder-magenta.svg" = [ "folder_color_pink" ];
      "places/folder-mail.svg" = [
        "mail-folder-inbox" "mail-folder-outbox" "mail-folder-sent" "mail-inbox" "mail-mailbox" "mail-outbox" "mail-sent"
        "stock_inbox" "stock_outbox" "stock_sent-mail"
      ];
      "places/folder-open.svg" = [ "folder-drag-accept" "folder-visiting" ];
      "places/folder-orange.svg" = [ "folder_color_orange" ];
      "places/folder-red.svg" = [ "folder_color_red" ];
      "places/folder-remote.svg" = [
        "gnome-fs-ftp" "gnome-fs-nfs" "gnome-fs-share" "gnome-fs-smb" "gnome-fs-ssh" "gnome-mime-x-directory-smb-share"
        "network"
      ];
      "places/folder-search.svg" = [ "application-x-gnome-saved-search" "folder-saved-search" ];
      "places/folder-violet.svg" = [ "folder_color_purple" ];
      "places/folder-yellow.svg" = [ "folder_color_yellow" ];
      "places/folder.svg" = [ "gnome-fs-directory" "gtk-directory" ];
      "places/network-server.svg" = [
        "gnome-fs-server" "gnome-mime-x-directory-nfs-server" "gnome-mime-x-directory-smb-server" "redhat-network-server"
        "server"
      ];
      "places/network-workgroup.svg" = [
        "gnome-fs-network" "gnome-mime-x-directory-smb-workgroup" "gtk-network" "network_local"
      ];
      "places/start-here.svg" = [ "distributor-logo" "distributor-logo-elementaryos" "gnome-main-menu" "novell-button" ] ++ prefix "distributor-logo-" startDistros ++ prefix "start-here-" startDistros;
      "places/user-desktop.svg" = [ "cs-desktop" "desktop-panel" "gnome-fs-desktop" "show-desktop" ];
      "places/user-home.svg" = [ "folder_home" "gnome-fs-home" ];
      "places/user-trash.svg" = [ "emptytrash" "folder-trash" "gnome-fs-trash-empty" "gnome-stock-trash" "xfce-trash_empty" ];
    };
    devices = {
      "devices/audio-card.svg" = [ "yast_soundcard" ];
      "devices/audio-input-microphone.svg" = [ "gnome-stock-mic" "stock_mic" ];
      "devices/battery.svg" = [ "ac-adapter" "gnome-dev-battery" ];
      "devices/camera-photo.svg" = [ "accessories-camera" "camera_unmount" ];
      "devices/computer.svg" = [ "gnome-dev-computer" "gnome-fs-client" "system" ];
      "devices/drive-harddisk-ieee1394.svg" = [ "drive-harddisk-firewire" ];
      "devices/drive-harddisk.svg" = [
        "drive-partition" "gnome-dev-harddisk" "gnome-dev-harddisk-1394" "gnome-dev-harddisk-usb" "gtk-harddisk"
        "hdd_unmount" "yast_HD" "yast_idetude"
      ];
      "devices/drive-multidisk.svg" = [ "drive-multipartition" ];
      "devices/drive-optical.svg" = [ "drive-cdrom" "gnome-dev-cdrom" "gnome-dev-dvd" ];
      "devices/drive-removable-media.svg" = [
        "drive-removable-media-firewire" "gnome-dev-jazdisk" "gnome-dev-removable" "gnome-dev-removable-1394"
        "gnome-dev-removable-usb" "gnome-dev-zipdisk" "media-jaz" "media-removable" "media-tape" "media-zip"
        "removable-media" "usbpendrive_unmount"
      ];
      "devices/input-gaming.svg" = [ "joystick" "yast_joystick" ];
      "devices/input-keyboard.svg" = [ "gnome-dev-keyboard" "keyboard" "kxkb" "xfce4-keyboard" ];
      "devices/input-mouse.svg" = [
        "cs-mouse" "gnome-dev-mouse-ball" "gnome-dev-mouse-optical" "mouse" "xfce4-mouse" "yast_mouse"
      ];
      "devices/input-tablet.svg" = [ "cs-tablet" ];
      "devices/media-flash.svg" = [ "gnome-dev-media-cf" "gnome-dev-media-ms" "gnome-dev-media-sdmmc" "gnome-dev-media-sm" ];
      "devices/media-floppy.svg" = [ "3floppy_unmount" "gnome-dev-floppy" "gtk-floppy" "system-floppy" ];
      "devices/media-optical-audio.svg" = [ "media-cdrom-audio" ];
      "devices/media-optical-blueray.svg" = [ "media-optical-blu-ray" ];
      "devices/media-optical-dvd.svg" = [ "media-dvd" ];
      "devices/media-optical-recordable.svg" = [ "media-cdr" "media-cdrw" "media-dvdrw" "media-optical-copy" ];
      "devices/media-optical-video.svg" = [ "media-optical-cd-video" ];
      "devices/media-optical.svg" = [
        "cdrom_unmount" "cdwriter_unmount" "dvd_unmount" "gnome-dev-cdrom-audio" "gnome-dev-disc-cdr" "gnome-dev-disc-cdrw"
        "gnome-dev-disc-dvdr" "gnome-dev-disc-dvdr-plus" "gnome-dev-disc-dvdram" "gnome-dev-disc-dvdrom"
        "gnome-dev-disc-dvdrw" "gtk-cdrom" "media-cdrom"
      ];
      "devices/multimedia-player.svg" = [ "gnome-dev-ipod" "ipod_mount" "music-player" ];
      "devices/network-bluetooth.svg" = [ "blueman-device" "bluetooth" ];
      "devices/network-modem.svg" = [ "gnome-modem" "modem" ];
      "devices/network-wired.svg" = [ "gnome-dev-ethernet" ];
      "devices/network-wireless.svg" = [ "gnome-dev-wavelan" "nm-device-wireless" ];
      "devices/pda1.svg" = [ "pda" ];
      "devices/phone.svg" = [ "network-cellular" "stock_cell-phone" ];
      "devices/printer.svg" = [
        "cs-printer" "document-printer" "gnome-dev-printer" "gnome-dev-printer-new" "preferences-desktop-printer"
        "printer-laser" "printer-remote" "printer1" "printmgr" "stock_printers" "xfce-printer" "yast_printer"
      ];
      "devices/scanner.svg" = [ "org.gnome.SimpleScan" ];
      "devices/video-display.svg" = [ "cs-screen" "display" "xfce4-display" ];
    };
    mimetypes = {
      "apps/mail.svg" = [ "application-msoutlook" ];
      "mimetypes/application-certificate.svg" = [ "stock_certificate" ];
      "mimetypes/application-epub+zip.svg" = [
        "accessories-ebook-reader" "application-x-ebook" "application-x-epub" "application-x-fictionbook"
      ];
      "mimetypes/application-msword.svg" = [
        "application-sxw" "application-vnd.ms-word" "application-vnd.ms-word.document.macroEnabled.12"
        "application-vnd.ms-word.document.macroenabled.12" "application-vnd.sun.xml.writer" "application-vnd.wordperfect"
        "application-wps-office.doc" "application-wps-office.docx" "application-x-abiword" "application-x-applix-word"
        "application-x-kword" "application-x-mswrite"
      ];
      "mimetypes/application-pdf.svg" = [ "viewpdf" ];
      "mimetypes/application-pgp-keys.svg" = [ "application-pgp" ];
      "mimetypes/application-pkix-cert.svg" = [ "application-pkix-cerl" ];
      "mimetypes/application-rss+xml.svg" = [ "internet-feed" ];
      "mimetypes/application-vnd.android.package-archive.svg" = [ "apk" "package-x-apk" ];
      "mimetypes/application-vnd.apple.pkpass.svg" = [ "apple-vnd.apple.pkpasses" "application-vnd.apple.pkpasses" ];
      "mimetypes/application-vnd.debian.binary-package.svg" = [ "application-x-deb" "package-gdebi" "package-x-deb" ];
      "mimetypes/application-vnd.flatpak.svg" = [ "text-x-flatpak" ];
      "mimetypes/application-vnd.kde.fontspackage.svg" = [ "fonts-package" ];
      "mimetypes/application-vnd.ms-excel.svg" = [
        "application-vnd.ms-excel.addin.macroenabled.12" "application-vnd.ms-excel.sheet.binary.macroenabled.12"
        "application-vnd.ms-excel.sheet.macroEnabled.12" "application-vnd.ms-excel.sheet.macroenabled.12"
        "application-vnd.sun.xml.calc" "application-wps-office.xls" "application-wps-office.xlsx"
        "application-x-applix-spreadsheet" "application-x-gnumeric" "application-x-quattropro" "libreoffice-spreadsheet"
        "openofficeorg-oasis-spreadsheet" "openofficeorg-spreadsheet" "openofficeorg3-oasis-spreadsheet"
        "openofficeorg3-spreadsheet"
      ];
      "mimetypes/application-vnd.ms-powerpoint.svg" = [ "application-vnd.ms-powerpoint.presentation.macroEnabled.12" ];
      "mimetypes/application-vnd.oasis.opendocument.chart.svg" = [ "x-office-chart" ];
      "mimetypes/application-vnd.oasis.opendocument.database.svg" = [
        "application-ms-access" "application-vnd.ms-access" "libreoffice-database" "office-database" "x-office-database"
      ];
      "mimetypes/application-vnd.oasis.opendocument.formula.svg" = [
        "application-mathml+xml" "application-vnd.sun.xml.math" "application-x-kformula" "libreoffice-formula"
        "libreoffice-oasis-formula"
      ];
      "mimetypes/application-vnd.oasis.opendocument.graphics-template.svg" = [
        "gnome-mime-application-vnd.oasis.opendocument.graphics-template" "gnome-mime-application-vnd.sun.xml.draw.template"
        "x-office-drawing-template"
      ];
      "mimetypes/application-vnd.oasis.opendocument.graphics.svg" = [
        "application-illustrator" "application-vnd.oasis.opendocument.draw.template"
        "application-vnd.oasis.opendocument.drawing" "application-vnd.oasis.opendocument.drawing.template"
        "application-vnd.sun.xml.draw" "application-vnd.sun.xml.draw.template" "application-vnd.visio"
        "application-x-kontour" "gnome-mime-application-vnd.oasis.opendocument.graphics"
        "gnome-mime-application-vnd.oasis.opendocument.image" "gnome-mime-application-vnd.sun.xml.draw"
        "image-vnd.adobe.illustrator" "libreoffice-drawing" "libreoffice-drawing-template" "libreoffice-oasis-drawing"
        "libreoffice-oasis-drawing-template" "openofficeorg-drawing" "openofficeorg-drawing-template"
        "openofficeorg-oasis-drawing" "openofficeorg-oasis-drawing-template" "openofficeorg3-drawing"
        "openofficeorg3-drawing-template" "openofficeorg3-oasis-drawing" "openofficeorg3-oasis-drawing-template"
        "x-office-drawing"
      ];
      "mimetypes/application-vnd.oasis.opendocument.presentation-template.svg" = [
        "application-vnd.ms-powerpoint.template.macroenabled.12"
        "application-vnd.openxmlformats-officedocument.presentationml.template" "application-vnd.sun.xml.impress.template"
        "application-wps-office.pot" "application-wps-office.potx"
        "gnome-mime-application-vnd.oasis.opendocument.presentation-template"
        "gnome-mime-application-vnd.sun.xml.impress.template" "libreoffice-oasis-presentation-template"
        "libreoffice-presentation-template" "openofficeorg-oasis-presentation-template" "openofficeorg-presentation-template"
        "openofficeorg3-oasis-presentation-template" "openofficeorg3-presentation-template" "x-office-presentation-template"
      ];
      "mimetypes/application-vnd.oasis.opendocument.presentation.svg" = [
        "application-vnd.ms-powerpoint" "application-vnd.ms-powerpoint.addin.macroenabled.12"
        "application-vnd.ms-powerpoint.presentation.macroenabled.12" "application-vnd.ms-powerpoint.slide.macroenabled.12"
        "application-vnd.ms-powerpoint.slideshow.macroenabled.12"
        "application-vnd.openxmlformats-officedocument.presentationml.presentation" "application-vnd.sun.xml.impress"
        "application-wps-office.ppt" "application-wps-office.pptx" "gnome-mime-application-magicpoint"
        "gnome-mime-application-vnd.ms-powerpoint" "gnome-mime-application-vnd.oasis.opendocument.presentation"
        "gnome-mime-application-vnd.stardivision.impress" "gnome-mime-application-vnd.sun.xml.impress"
        "gnome-mime-application-x-kpresenter" "kpresenter_kpr" "libreoffice-presentation" "openofficeorg-oasis-presentation"
        "openofficeorg-presentation" "openofficeorg3-oasis-presentation" "openofficeorg3-presentation"
        "x-office-presentation"
      ];
      "mimetypes/application-vnd.oasis.opendocument.spreadsheet-template.svg" = [
        "application-vnd.ms-excel.template.macroenabled.12"
        "application-vnd.openxmlformats-officedocument.spreadsheetml.template" "application-vnd.sun.xml.calc.template"
        "application-wps-office.xlt" "application-wps-office.xltx"
        "gnome-mime-application-vnd.oasis.opendocument.spreadsheet-template"
        "gnome-mime-application-vnd.sun.xml.calc.template" "libreoffice-oasis-spreadsheet-template"
        "libreoffice-spreadsheet-template" "openofficeorg-oasis-spreadsheet-template" "openofficeorg-spreadsheet-template"
        "openofficeorg3-oasis-spreadsheet-template" "openofficeorg3-spreadsheet-template" "x-office-spreadsheet-template"
      ];
      "mimetypes/application-vnd.oasis.opendocument.text-master.svg" = [
        "application-vnd.sun.xml.writer.global" "libreoffice-master-document" "libreoffice-oasis-master-document"
      ];
      "mimetypes/application-vnd.oasis.opendocument.text-template.svg" = [
        "application-msword-template" "application-vnd.ms-word.template.macroenabled.12"
        "application-vnd.oasis.opendocument.web-template"
        "application-vnd.openxmlformats-officedocument.wordprocessingml.template" "application-vnd.sun.xml.writer.template"
        "application-wps-office.dot" "application-wps-office.dotx"
        "gnome-mime-application-vnd.oasis.opendocument.text-template" "gnome-mime-application-vnd.sun.xml.writer.template"
        "libreoffice-oasis-text-template" "libreoffice-oasis-web-template" "libreoffice-text-template"
        "openofficeorg-oasis-text-template" "openofficeorg-text-template" "openofficeorg3-oasis-text-template"
        "openofficeorg3-text-template" "text-x-godot" "x-office-document-template"
      ];
      "mimetypes/application-vnd.rar.svg" = [ "package-x-rar" "rar" ];
      "mimetypes/application-x-7z-compressed.svg" = [ "application-7z" "application-x-7z" "application-x-7zip" "package-x-7zip" ];
      "mimetypes/application-x-bzip.svg" = [ "package-x-bzip" ];
      "mimetypes/application-x-compressed-tar.svg" = [
        "application-x-gz-compressed-tar" "application-x-gzip-compressed-tar" "gnome-mime-application-x-gzip-compressed-tar"
        "package-x-tar"
      ];
      "mimetypes/application-x-executable.svg" = [
        "binary" "exec" "gnome-fs-executable" "gnome-mime-application-x-executable"
        "gnome-mime-application-x-ms-dos-executable"
      ];
      "mimetypes/application-x-gzip.svg" = [ "application-x-gz" "package-x-gzip" ];
      "mimetypes/application-x-ipod-firmware.svg" = [ "application-x-firmware" "x-firmware" ];
      "mimetypes/application-x-rpm.svg" = [ "package-x-rpm" ];
      "mimetypes/application-x-subrip.svg" = [ "application-x-srt" "application-x-srtrip" "text-x-mpsub" "text-x-subviewer" ];
      "mimetypes/application-x-wine-extension-unknown.svg" = [
        "application-vnd.openofficeorg.extension" "application-x-addon" "extension" "libpeas-plugin" "libreoffice-extension"
        "openofficeorg-extension" "openofficeorg3-extension" "x-kde-nsplugin-generated"
      ];
      "mimetypes/application-x-xz-compressed-tar.svg" = [ "package-x-xz" ];
      "mimetypes/application-zip.svg" = [
        "application-archive" "application-archive-zip" "application-x-zip" "gnome-mime-application-x-zip" "package-x-zip"
        "zip"
      ];
      "mimetypes/audio-x-ape.svg" = [ "audio-x-monkey" ];
      "mimetypes/audio-x-generic.svg" = [
        "audio-x-playlist" "audiobook" "gnome-mime-application-ogg" "gnome-mime-audio" "playlist" "playlist-automatic"
        "playlist-queue" "playlist-similar" "podcast" "sound" "x-media-podcast"
      ];
      "mimetypes/audio-x-wav.svg" = [ "audio-vnd.wave" ];
      "mimetypes/font.svg" = [
        "font-x-generic" "font_bitmap" "font_truetype" "font_type1" "gnome-mime-application-x-font-afm"
        "gnome-mime-application-x-font-bdf" "gnome-mime-application-x-font-linux-psf" "gnome-mime-application-x-font-pcf"
        "gnome-mime-application-x-font-sunos-news" "gnome-mime-application-x-font-ttf" "gnome-mime-x-font-afm"
      ];
      "mimetypes/image-vnd.adobe.photoshop.svg" = [ "application-photoshop" ];
      "mimetypes/image-x-generic.svg" = [
        "application-dicom" "gnome-mime-application-x-killustrator" "gnome-mime-image" "image"
      ];
      "mimetypes/libreoffice-oasis-spreadsheet.svg" = [
        "application-vnd.openxmlformats-officedocument.spreadsheetml.sheet" "gnome-mime-application-vnd.lotus-1-2-3"
        "gnome-mime-application-vnd.ms-excel" "gnome-mime-application-vnd.oasis.opendocument.spreadsheet"
        "gnome-mime-application-vnd.stardivision.calc" "gnome-mime-application-vnd.sun.xml.calc"
        "gnome-mime-application-x-applix-spreadsheet" "gnome-mime-application-x-gnumeric" "gnome-mime-application-x-kspread"
        "spreadsheet" "x-office-spreadsheet"
      ];
      "mimetypes/libreoffice-oasis-text.svg" = [
        "application-msonenote" "application-vnd.ms-publisher"
        "application-vnd.openxmlformats-officedocument.wordprocessingml.document" "document" "gnome-mime-application-msword"
        "gnome-mime-application-pdf" "gnome-mime-application-postscript" "gnome-mime-application-rtf"
        "gnome-mime-application-vnd.oasis.opendocument.text" "gnome-mime-application-vnd.stardivision.writer"
        "gnome-mime-application-vnd.sun.xml.writer" "gnome-mime-application-wordperfect" "gnome-mime-application-x-abiword"
        "gnome-mime-application-x-applix-word" "gnome-mime-application-x-dvi" "gnome-mime-application-x-gzpostscript"
        "gnome-mime-application-x-kword" "gnome-mime-application-x-scribus" "gnome-mime-application-x-tex" "libreoffice-text"
        "odf" "office-document" "openofficeorg-oasis-text" "openofficeorg-text" "openofficeorg3-oasis-text"
        "openofficeorg3-text" "package_wordprocessing" "vnd.ms-publisher" "wordprocessing" "x-office" "x-office-document"
      ];
      "mimetypes/multipart-encrypted.svg" = [ "encrypted" ];
      "mimetypes/package-x-generic.svg" = [
        "application-x-package-list" "application-x-xar" "deb" "folder_tar" "gnome-mime-application-x-7z-compressed"
        "gnome-mime-application-x-archive" "gnome-mime-application-x-arj" "gnome-mime-application-x-bzip"
        "gnome-mime-application-x-bzip-compressed-tar" "gnome-mime-application-x-compress"
        "gnome-mime-application-x-compressed-tar" "gnome-mime-application-x-cpio" "gnome-mime-application-x-cpio-compressed"
        "gnome-mime-application-x-deb" "gnome-mime-application-x-gzip" "gnome-mime-application-x-jar"
        "gnome-mime-application-x-lha" "gnome-mime-application-x-lhz" "gnome-mime-application-x-lzma"
        "gnome-mime-application-x-lzma-compressed-tar" "gnome-mime-application-x-rar" "gnome-mime-application-x-rpm"
        "gnome-mime-application-x-stuffit" "gnome-mime-application-x-tar" "gnome-mime-application-x-tarz"
        "gnome-mime-application-zip" "gnome-package" "package-x-arc" "package-x-xar" "rpm" "tar" "x-package-repository"
      ];
      "mimetypes/text-calendar.svg" = [ "gnome-mime-text-x-vcalendar" "stock_calendar" "x-office-calendar" ];
      "mimetypes/text-csharp.svg" = [ "text-x-c#" ];
      "mimetypes/text-css.svg" = [ "text-x-css" ];
      "mimetypes/text-csv.svg" = [ "text-x-csv" ];
      "mimetypes/text-dockerfile.svg" = [ "text-x-dockerfile" ];
      "mimetypes/text-html.svg" = [
        "gnome-mime-application-vnd.oasis.opendocument.text-web" "gnome-mime-application-x-php"
        "gnome-mime-application-xhtml+xml" "gnome-mime-text-html" "gnome-mime-text-vnd.wap.wml" "html" "text-x-html"
        "viewhtml" "www"
      ];
      "mimetypes/text-javascript.svg" = [ "application-javascript" "application-x-javascript" "text-x-javascript" ];
      "mimetypes/text-x-generic.svg" = [
        "application-vnd.ms-infopath" "application-vnd.nokia.xml.qt.resource" "application-x-audacity-project"
        "application-x-generic" "application-x-homebank" "application-x-kcsrc" "application-x-kdenlive"
        "application-x-kdenlivetitle" "application-x-keepass" "application-x-kexi-connectiondata"
        "application-x-kexiproject-shortcut" "application-x-kgetlist" "application-x-kmymoney" "application-x-kplato"
        "application-x-kvtml" "application-x-mono-develop-xib" "application-x-planner" "application-x-plasma"
        "application-x-siag" "application-x-sif" "application-x-skg" "application-x-skgc" "ascii" "gnome-fs-regular"
        "gnome-mime-text" "gtk-file" "inode-symlink" "mime_ascii" "misc" "model" "package_editors" "template_source" "text"
        "text-rtf" "text-x-generic-template" "text-x-preview" "txt" "txt2" "unknown" "uri-mms" "uri-mmst" "uri-pnm"
        "uri-rtspt" "uri-rtspu" "viewbib" "viewdvi" "viewps"
      ];
      "mimetypes/text-x-python.svg" = [ "application-x-python" ];
      "mimetypes/text-x-rust.svg" = [ "application-x-rs" "application-x-rust" "text-x-rs" ];
      "mimetypes/text-x-script.svg" = [
        "gnome-mime-application-x-perl" "gnome-mime-application-x-python-bytecode" "gnome-mime-application-x-shellscript"
        "gnome-mime-text-x-csh" "gnome-mime-text-x-python" "gnome-mime-text-x-sh" "gnome-mime-text-x-zsh" "shellscript"
        "stock_script" "text-r" "text-x-R" "text-x-boo" "text-x-c" "text-x-c++" "text-x-cheader" "text-x-just" "text-x-nim"
        "text-x-perl" "text-x-python2" "text-x-r" "text-x-r-source" "text-x-ron" "text-x-ruby" "text-x-typst"
      ];
      "mimetypes/text-xml.svg" = [ "text-x-json" "text-x-xml" ];
      "mimetypes/video-vnd.rn-realvideo.svg" = [ "audio-vnd.rn-realvideo" ];
      "mimetypes/video-x-generic.svg" = [
        "application-x-matroska" "gnome-mime-application-vnd.rn-realmedia" "gnome-mime-application-vnd.rn-realmedia-secure"
        "gnome-mime-application-vnd.rn-realmedia-vbr" "gnome-mime-application-x-shockwave-flash" "gnome-mime-video"
        "media-video" "video" "video-vivo"
      ];
      "mimetypes/video-x-ms-wmv.svg" = [ "video-x-wmv" ];
      "mimetypes/x-office-address-book.svg" = [
        "contents2" "gnome-mime-text-x-vcard" "office-contact" "stock_addressbook" "x-office-addressbook" "x-office-contact"
      ];
      "places/folder-remote.svg" = [ "application-x-remote-connection" "application-x-vnc" ];
    };
    categories = {
      "apps/preferences-system.svg" = [
        "cs-details" "org.gnome.Settings" "package_settings" "redhat-system_settings" "system-settings"
        "xfce-system-settings"
      ];
      "categories/applications-development.svg" = [ "gnome-devel" "redhat-programming" ];
      "categories/applications-education-matematic.svg" = [ "applications-education-mathematics" ];
      "categories/applications-games.svg" = [ "gnome-joystick" "package_games" "redhat-games" "xfce-games" ];
      "categories/applications-graphics.svg" = [ "gnome-graphics" "package_graphics" "redhat-graphics" "xfce-graphics" ];
      "categories/applications-internet.svg" = [ "package_network" "redhat-internet" "stock_internet" "xfce-internet" ];
      "categories/applications-multimedia.svg" = [
        "gnome-multimedia" "package_multimedia" "redhat-sound_video" "xfce-multimedia"
      ];
      "categories/applications-office.svg" = [ "gnome-applications" "package_office" "redhat-office" "xfce-office" ];
      "categories/applications-other.svg" = [ "gnome-other" ];
      "categories/applications-science.svg" = [ "applications-education-science" ];
      "categories/applications-system.svg" = [ "gnome-system" "package_system" "redhat-system_tools" ];
      "categories/applications-utilities.svg" = [
        "applications-accessories" "gnome-util" "package_utilities" "redhat-accessories" "xfce-utils"
      ];
      "preferences/preferences-desktop-accessibility.svg" = [
        "accessibility" "accessibility_section" "cs-universal-access" "preferences-desktop-accessibility-pointing"
        "preferences-desktop-accessibility-zoom"
      ];
      "preferences/preferences-desktop-default-applications.svg" = [
        "cs-default-applications" "gnome-settings-default-applications" "preferences-desktop-applications"
      ];
      "preferences/preferences-desktop-display-color.svg" = [
        "cs-color" "gnome-color-manager" "preferences-color" "unity-color-panel"
      ];
      "preferences/preferences-desktop-font.svg" = [ "applications-font" "applications-fonts" "cs-fonts" "font-viewer" ];
      "preferences/preferences-desktop-keyboard.svg" = [ "cs-keyboard" ];
      "preferences/preferences-desktop-locale.svg" = [ "cs-language" "cs-region" ];
      "preferences/preferences-desktop-notification.svg" = [
        "cs-notifications" "mate-notification-properties" "preferences-desktop-notifications"
        "preferences-system-notifications" "xfce4-notifyd"
      ];
      "preferences/preferences-desktop-peripherals.svg" = [ "input_devices_settings" ];
      "preferences/preferences-desktop-sound.svg" = [ "cs-sound" "preferences-system-sound" "unity-sound-panel" ];
      "preferences/preferences-desktop-user-password.svg" = [ "preferences-desktop-personal" ];
      "preferences/preferences-desktop-wallpaper.svg" = [ "cs-backgrounds" ];
      "preferences/preferences-desktop.svg" = [
        "cs-cat-prefs" "cs-general" "gnome-control-center" "gnome-settings" "gtk-preferences" "redhat-preferences"
        "xfce4-settings"
      ];
      "preferences/preferences-online-accounts.svg" = [ "goa-panel" "preferences-desktop-online-accounts" ];
      "preferences/preferences-system-bluetooth.svg" = [ "cs-bluetooth" ];
      "preferences/preferences-system-network-share.svg" = [ "preferences-system-sharing" ];
      "preferences/preferences-system-network.svg" = [ "cs-network" "mate-network-properties" "networkmanager" ];
      "preferences/preferences-system-power-management.svg" = [
        "cs-power" "gnome-power-manager" "mate-power-manager" "org.gnome.PowerStats" "preferences-system-power"
        "unity-power-panel" "xfpm-ac-adapter"
      ];
      "preferences/preferences-system-startup.svg" = [
        "cs-startup-programs" "gnome-session" "gnome-session-properties" "mate-session-properties"
        "preferences-system-session" "session-properties" "xfce4-session"
      ];
      "preferences/preferences-system-time.svg" = [ "cs-date-time" "time-admin" "unity-datetime-panel" ];
      "preferences/preferences-system-users.svg" = [ "credentials-preferences" "user_auth" ];
      "preferences/preferences-system-windows-behavior.svg" = [ "cs-windows" ];
      "preferences/system-lock-screen.svg" = [ "cs-login" "cs-privacy" "login" "preferences-system-privacy" ];
    };
    apps = {
      "apps/accessories-calculator.svg" = [
        "calc" "dev.edfloreshz.Calculator" "gnome-calculator" "kcalc" "org.gnome.Calculator"
      ];
      "apps/accessories-character-map.svg" = [ "gnome-character-map" "gucharmap" "kcharselect" ];
      "apps/accessories-text-editor.svg" = [ "gedit" "gedit-icon" "kedit" "org.gnome.gedit" "org.kde.kwrite" "text-editor" ];
      "apps/filelight.svg" = [ "baobab" "disk-usage-analyzer" "org.gnome.baobab" ];
      "apps/firewall.svg" = [ "cs-firewall" "preferences-system-firewall" "system-config-firewall" ];
      "apps/gphoto.svg" = [
        "eog" "eom" "gnome-photos" "lximage" "lximage-qt" "multimedia-photo-manager" "multimedia-photo-viewer"
        "org.gnome.Photos" "org.gnome.eog"
      ];
      "apps/help-browser.svg" = [ "gnome-help" "help-contents" "help-faq" "susehelpcenter" ];
      "apps/internet-web-browser.svg" = [ "browser" "redhat-web-browser" "webbrowser-app" ];
      "apps/kaddressbook.svg" = [
        "addressbook" "gnome-contacts" "office-address-book" "office-addressbook" "org.gnome.Contacts"
      ];
      "apps/kdict.svg" = [ "accessories-dictionary" ];
      "apps/ksnapshot.svg" = [
        "accessories-screenshot" "accessories-screenshot-tool" "applets-screenshooter" "gnome-screenshot"
        "org.xfce.screenshooter"
      ];
      "apps/mail.svg" = [ "email" "internet-mail" "mail-client" "mail-generic" "mail_generic" "redhat-email" "xfce-mail" ];
      "apps/office-calendar.svg" = [
        "gnome-calendar" "org.gnome.Calendar" "preferences-calendar-and-tasks" "xfcalendar" "ximian-evolution-calendar"
      ];
      "apps/org.gnome.DiskUtility.svg" = [ "disk-utility" "disks" "gnome-disks" "org.gnome.DiskUtility.Devel" "palimpsest" ];
      "apps/org.kde.neochat.svg" = [ "chat" "internet-chat" ];
      "apps/org.videolan.VLC.svg" = [ "multimedia-video-player" "org.gnome.Totem" "totem" ];
      "apps/system-file-manager.svg" = [
        "file-manager" "kfm" "nautilus" "org.gnome.Files" "org.gnome.Nautilus" "redhat-filemanager" "xfce-filemanager"
      ];
      "apps/system-software-install.svg" = [ "pamac" "synaptic" "system-software-package-manager" ];
      "apps/system-software-update.svg" = [ "mintupdate" "preferences-updates-and-recovery" "update-manager" "zen-icon" ];
      "apps/utilities-file-archiver.svg" = [
        "archive-manager" "archivemanager" "file-roller" "org.gnome.ArchiveManager" "org.kde.ark"
      ];
      "apps/utilities-log-viewer.svg" = [ "logviewer" ];
      "apps/utilities-system-monitor.svg" = [ "gnome-monitor" "ksysguard" "org.gnome.SystemMonitor" ];
      "apps/utilities-terminal.svg" = [
        "gksu-root-terminal" "gnome-xterm" "lxterminal" "openterm" "org.gnome.Terminal" "utilities-root-terminal"
        "utilities-terminal-alt" "utilities-x-terminal" "xfce-terminal" "xterm-color" "xterm-color_32x32" "xterm-color_48x48"
        "xterm_32x32" "xterm_48x48"
      ];
      "apps/xclock.svg" = [ "accessories-clock" "alarm-clock" ];
      "devices/multimedia-player.svg" = [ "multimedia-audio-player" ];
      "devices/video-display.svg" = [
        "cs-display" "gnome-display-properties" "mate-preferences-desktop-display" "unity-display-panel"
      ];
      "mimetypes/application-pdf.svg" = [ "accessories-document-viewer" "evince" "graphics-viewer-document" "org.gnome.Evince" ];
      "preferences/preferences-desktop-accessibility.svg" = [
        "access" "accessibility-directory" "gnome-settings-accessibility-technologies"
      ];
      "preferences/preferences-desktop-font.svg" = [ "fonts" "gnome-settings-font" ];
      "preferences/preferences-desktop-keyboard.svg" = [
        "gnome-settings-keybindings" "key_bindings" "preferences-desktop-keyboard-shortcuts"
      ];
      "preferences/preferences-desktop-locale.svg" = [ "config-language" "locale" ];
      "preferences/preferences-desktop-screensaver.svg" = [ "kscreensaver" "screensaver" "xscreensaver" ];
      "preferences/preferences-desktop-sound.svg" = [
        "arts" "gnome-mixer" "gnome-settings-sound" "kcmsound" "knotify" "multimedia" "multimedia-volume-control"
        "volume-knob" "xfce4-mixer" "xfce4-sound"
      ];
      "preferences/preferences-desktop-theme.svg" = [ "gnome-settings-theme" "style" ];
      "preferences/preferences-desktop-user-password.svg" = [ "password-manager" "passwords" ];
      "preferences/preferences-desktop-wallpaper.svg" = [ "background" "gnome-settings-background" "xfce4-backdrop" ];
      "preferences/preferences-system-network-proxy.svg" = [ "proxy" "proxy-config" "stock_proxy" ];
      "preferences/preferences-system-network-remote.svg" = [ "gnome-remote-desktop" ];
      "preferences/preferences-system-windows.svg" = [ "gnome-window-manager" "kcmkwm" "xfwm4" ];
      "preferences/system-users.svg" = [ "config-users" "cs-user" "cs-user-accounts" "user-info" "userinfo" ];
    };
    actions = {
      "actions/archive-extract.svg" = [ "extract-archive" ];
      "actions/archive-insert-directory.svg" = [ "add-folder-to-archive" ];
      "actions/archive-insert.svg" = [ "add-files-to-archive" ];
      "actions/folder-new.svg" = [ "folder_new" "stock_new-dir" ];
      "actions/go-bottom.svg" = [ "bottom" "gtk-goto-bottom" "stock_bottom" ];
      "actions/go-down.svg" = [ "down" "gtk-go-down" "stock_down" ];
      "actions/go-first.svg" = [ "gtk-goto-first-ltr" "gtk-goto-last-rtl" "start" "stock_first" ];
      "actions/go-home.svg" = [ "gohome" "gtk-home" "kfm_home" "redhat-home" "stock_home" ];
      "actions/go-jump.svg" = [ "gtk-jump-to-ltr" "gtk-jump-to-rtl" ];
      "actions/go-last.svg" = [ "finish" "go-last-rtl" "gtk-goto-first-rtl" "gtk-goto-last-ltr" "stock_last" ];
      "actions/go-next.svg" = [ "forward" "go-previous-rtl" "gtk-go-back-rtl" "gtk-go-forward-ltr" "next" "stock_right" ];
      "actions/go-previous.svg" = [ "back" "go-next-rtl" "gtk-go-back-ltr" "gtk-go-forward-rtl" "previous" "stock_left" ];
      "actions/go-top.svg" = [ "gtk-goto-top" "stock_top" "top" ];
      "actions/go-up.svg" = [ "gtk-go-up" "stock_up" "up" ];
    };
  };
}
