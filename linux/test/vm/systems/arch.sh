# Arch Linux ARM has no image of a disk, only the files of one: Debian's machine is changed into it (to_arch of guest.sh).
from=https://cloud.debian.org/images/cloud/trixie/latest
image=debian-13-generic-arm64.qcow2
sums=SHA512SUMS
files=http://os.archlinuxarm.org/os/ArchLinuxARM-aarch64-latest.tar.gz
row=Arch
sessions=(plasma sway hyprland)

desktops() {
  has plasma-desktop sddm konsole xdg-desktop-portal-kde firefox noto-fonts-cjk qt6-tools base-devel
  has sway hyprland waybar foot xdg-desktop-portal-gtk xdg-desktop-portal-wlr
  has python-gobject gtk3 gtk4 python-pyqt6
}
