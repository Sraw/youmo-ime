# Cinnamon stands for Linux Mint, which has nothing for arm64.
from=https://cloud.debian.org/images/cloud/trixie/latest
image=debian-13-generic-arm64.qcow2
sums=SHA512SUMS
row=Debian
sessions=(gnomex11 gnome cinnamon xfce)

desktops() {
  has linux-image-arm64 gnome-core gnome-session-xsession gnome-terminal gnome-shell-extension-appindicator fonts-noto-cjk \
    firefox-esr
  has cinnamon xfce4 xfce4-terminal lightdm xdg-desktop-portal-gtk
  has python3-gi gir1.2-gtk-3.0 gir1.2-gtk-4.0 python3-pyqt6
}
