# GNOME and KDE without a screen.
FROM ubuntu:26.04
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      fcitx5 fcitx5-frontend-gtk4 fcitx5-frontend-gtk3 dbus dbus-x11 python3-gi python3-dbusmock gir1.2-glib-2.0 \
      gnome-shell gjs gir1.2-gtk-4.0 mutter-common-bin \
      kwin-wayland libgl1-mesa-dri libegl1 g++ libwayland-dev libwayland-bin plasma-wayland-protocols \
      xvfb zenity imagemagick fonts-noto-cjk \
    && apt-get clean && rm -rf /var/lib/apt/lists/*
