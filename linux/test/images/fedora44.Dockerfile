# Loads the addon compiled in deb12, and nothing else.
FROM fedora:44
RUN dnf install -y --setopt=install_weak_deps=False fcitx5 ibus dbus-daemon python3-gobject-base findutils tar && dnf clean all
