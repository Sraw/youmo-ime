# The first of them: the packages for arm64 are made in it, in containers, which take most of its room.
disk=30
from=https://cloud-images.ubuntu.com/releases/26.04/release
image=ubuntu-26.04-server-cloudimg-arm64.img
sums=SHA256SUMS
row=Debian
sessions=(gnome plasma plasmax11)

desktops() {
  has linux-generic ubuntu-desktop-minimal language-pack-zh-hans language-pack-gnome-zh-hans fonts-noto-cjk
  has kde-plasma-desktop plasma-session-x11 sddm konsole qdbus-qt6
  has python3-gi gir1.2-gtk-3.0 gir1.2-gtk-4.0 python3-pyqt6
  snap list firefox >/dev/null 2>&1 || snap install firefox
}
