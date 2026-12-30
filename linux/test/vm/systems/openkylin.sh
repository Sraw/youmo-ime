# As deepin-25: an installer alone.
from=https://mirror.nju.edu.cn/openkylin-cdimage/3.0-SP1
image=openKylin-Desktop-V3.0-SP1-20261110-arm64.iso
sums=SHA256SUMS
disk=65
row=Debian
sessions=(ukui)

desktops() {
  has python3-gi gir1.2-gtk-3.0 gir1.2-gtk-4.0 python3-pyqt6
}
