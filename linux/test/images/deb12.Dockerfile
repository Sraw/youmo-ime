# The oldest system the packages are for: the addon and the engine are compiled here. X11 programs for the trials.
FROM debian:12
RUN apt-get update && apt-get install -y --no-install-recommends \
      g++ cmake make pkg-config dbus python3-gi binutils file curl ca-certificates \
      fcitx5 fcitx5-chinese-addons libfcitx5core-dev libfcitx5config-dev libfcitx5utils-dev \
      xvfb xauth xdotool xterm openbox imagemagick zenity gtk2.0-examples fcitx5-frontend-gtk2 fcitx5-frontend-gtk3 \
      fonts-noto-cjk locales \
    && sed -i 's/# *\(zh_CN.UTF-8\|en_US.UTF-8\)/\1/' /etc/locale.gen && locale-gen \
    && apt-get clean && rm -rf /var/lib/apt/lists/*
# the channel of ../../rust-toolchain.toml
ENV RUSTUP_HOME=/opt/rustup PATH=/opt/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
RUN curl -sSf https://sh.rustup.rs | CARGO_HOME=/opt/cargo sh -s -- -y --no-modify-path --profile minimal \
      --default-toolchain 1.100.1 -c clippy -c rustfmt
