# arch.Dockerfile for arm64, of Arch Linux ARM's own files: box.sh build arch in the vm, once vm/guest.sh arch-files is done
FROM youmo-linux:archarm
# no kernel is run of it; in a container pacman cannot shut itself in
RUN pacman-key --init && pacman-key --populate archlinuxarm && sed -i 's/^#\?DisableSandbox.*/DisableSandbox/' /etc/pacman.conf \
    && (pacman -Rdd --noconfirm linux-aarch64 linux-firmware || true) \
    && pacman -Syu --noconfirm --needed base-devel fcitx5 fcitx5-chinese-addons fcitx5-gtk ibus python-gobject \
      sway wtype grim foot chromium zenity noto-fonts-cjk mesa \
    && pacman -Scc --noconfirm && rm -rf /var/cache/pacman/pkg/*
