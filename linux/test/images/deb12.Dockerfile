# The oldest system the packages are for: the addon is compiled here. X11 programs for the trials.
FROM debian:12
RUN apt-get update && apt-get install -y --no-install-recommends \
      g++ cmake make pkg-config dbus python3-gi binutils file \
      fcitx5 fcitx5-chinese-addons libfcitx5core-dev libfcitx5config-dev libfcitx5utils-dev \
      xvfb xauth xdotool xterm openbox imagemagick zenity gtk2.0-examples fcitx5-frontend-gtk2 fcitx5-frontend-gtk3 \
      fonts-noto-cjk locales \
    && sed -i 's/# *\(zh_CN.UTF-8\|en_US.UTF-8\)/\1/' /etc/locale.gen && locale-gen \
    && apt-get clean && rm -rf /var/lib/apt/lists/*
