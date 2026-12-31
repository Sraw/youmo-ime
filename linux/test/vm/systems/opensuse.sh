# Tumbleweed; it takes Fedora's rpm.
from=https://download.opensuse.org/ports/aarch64/tumbleweed/appliances
image=openSUSE-Tumbleweed-Minimal-VM.aarch64-Cloud.qcow2
sums=$image.sha256
row=openSUSE
sessions=(plasma)

desktops() {
  has kernel-default xf86-input-libinput patterns-kde-kde_plasma sddm-qt6 konsole MozillaFirefox noto-sans-sc-fonts glibc-locale \
    qt6-tools-qdbus xdg-desktop-portal-kde6 xdg-desktop-portal-gtk dconf
  has audit python3-gobject typelib-1_0-Gtk-3_0 typelib-1_0-Gtk-4_0 python3-PyQt6
}
