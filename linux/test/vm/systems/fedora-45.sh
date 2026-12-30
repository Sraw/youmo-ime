# The rpm is made here, and SELinux is as it comes.
from=https://dl.fedoraproject.org/pub/fedora/linux/releases/45/Cloud/aarch64/images
image=Fedora-Cloud-Base-Generic-45-1.4.aarch64.qcow2
sums=Fedora-Cloud-45-1.4-aarch64-CHECKSUM
row=Fedora
sessions=(gnome plasma)

desktops() {
  has gdm gnome-shell gnome-session gnome-terminal gnome-shell-extension-appindicator nautilus xdg-desktop-portal-gnome \
    firefox google-noto-sans-cjk-fonts glibc-langpack-zh dconf audit
  has sddm plasma-desktop plasma-workspace konsole xdg-desktop-portal-kde qt6-qttools
  has python3-gobject gtk3 gtk4 python3-pyqt6
  # with the drivers of a screen
  has rpm-build kernel kernel-modules
}
