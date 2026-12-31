# IBus, and programs that type through it by their own modules. Not Ubuntu 26.04's image: the GNOME there would start this
# IBus where gnome.py has fcitx5 in its place.
FROM debian:13
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      ibus ibus-gtk3 ibus-gtk4 gir1.2-ibus-1.0 fcitx5 dbus dbus-x11 python3-gi gir1.2-glib-2.0 libglib2.0-bin procps \
      xvfb openbox xdotool imagemagick xterm zenity gir1.2-gtk-3.0 gir1.2-gtk-4.0 firefox-esr chromium konsole kwrite \
      fonts-noto-cjk \
    && apt-get clean && rm -rf /var/lib/apt/lists/*
