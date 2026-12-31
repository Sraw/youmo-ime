# Loads the addon compiled in deb12, and nothing else.
FROM linuxdeepin/deepin:25
RUN apt-get update && apt-get install -y --no-install-recommends fcitx5 dbus python3-gi gir1.2-glib-2.0 \
    && apt-get clean && rm -rf /var/lib/apt/lists/*
