# The newest fcitx5, and sway for the candidate window and Chromium.
FROM archlinux:latest
RUN pacman -Syu --noconfirm --needed fcitx5 fcitx5-chinese-addons fcitx5-gtk ibus python-gobject \
      sway wtype grim foot chromium zenity noto-fonts-cjk mesa \
    && pacman -Scc --noconfirm && rm -rf /var/cache/pacman/pkg/*
