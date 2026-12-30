# The rpm is made here, and SELinux is as it comes.
from=https://dl.fedoraproject.org/pub/fedora/linux/releases/44/Cloud/aarch64/images
image=Fedora-Cloud-Base-Generic-44-1.7.aarch64.qcow2
sums=Fedora-Cloud-44-1.7-aarch64-CHECKSUM
row=Fedora
sessions=(gnome plasma)

desktops() {
  has gdm gnome-shell gnome-session gnome-terminal gnome-shell-extension-appindicator nautilus xdg-desktop-portal-gnome \
    firefox google-noto-sans-cjk-fonts glibc-langpack-zh dconf audit
  has sddm plasma-desktop plasma-workspace konsole xdg-desktop-portal-kde qt6-qttools
  has python3-gobject gtk3 gtk4 python3-pyqt6
  has rpm-build
}
