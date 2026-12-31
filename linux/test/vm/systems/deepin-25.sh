# In Tart its installer fails as it writes the system, so what follows is untried; its trial session does run, let in by
# itself as liveuser, till the machine is shut down.
# An installer alone: put in by hand through its screen (vnc.py), as user test with the machine's password, ssh and the key
# after it; then all.sh with FROM=desktops. Its installer wants a disk of 64 GB, of which only what is written is taken.
from=https://cdimage.deepin.com/releases/25.3.0/arm64
image=deepin-desktop-community-25.3.0-arm64.iso
sums=SHA256SUMS
disk=65
row=Debian
sessions=(deepin)

desktops() {
  has python3-gi gir1.2-gtk-3.0 gir1.2-gtk-4.0 python3-pyqt6
}
