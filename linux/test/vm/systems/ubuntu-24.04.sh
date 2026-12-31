# The last Ubuntu whose GNOME has a session on X11.
from=https://cloud-images.ubuntu.com/releases/24.04/release
image=ubuntu-24.04-server-cloudimg-arm64.img
sums=SHA256SUMS
row=Debian
sessions=(gnomex11 without gnome)

desktops() {
  has linux-generic ubuntu-desktop-minimal gnome-terminal language-pack-zh-hans language-pack-gnome-zh-hans fonts-noto-cjk
  has python3-gi gir1.2-gtk-3.0 gir1.2-gtk-4.0 python3-pyqt6
  # the desktop's settings give the network to another, which has none of it yet
  netplan apply
  timeout 120 sh -c 'until resolvectl query api.snapcraft.io >/dev/null 2>&1; do sleep 2; done'
  snap list firefox >/dev/null 2>&1 || snap install firefox
}
