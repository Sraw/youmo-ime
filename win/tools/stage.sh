# Sourced by stage-dev.sh and stage-release.sh: how the Windows port is built on a Mac or Linux, and what lies beside the engine.
# ENGINE_DATA: where `./gradlew :app:assembleDebug` made what the engine has beside the text pack (default this
# checkout's app/build/generated)
# shellcheck shell=bash disable=SC2034
win=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
x64=$win/target/x86_64-pc-windows-msvc/release x86=$win/target/i686-pc-windows-msvc/release
# the icon of the settings program is compiled by LLVM's llvm-rc, which the NDK has
rc=$(/bin/ls "${ANDROID_HOME:-$HOME/Library/Android/sdk}"/ndk/*/toolchains/llvm/prebuilt/*/bin/llvm-rc | tail -1)
mkdir -p "$win/target/tools" && ln -sf "$rc" "$win/target/tools/llvm-rc"

# No path of this machine in what is built: added to .cargo/config.toml's flags, which RUSTFLAGS would replace.
remap="target.'cfg(all(windows, target_env = \"msvc\"))'.rustflags=['--remap-path-prefix=$HOME/.cargo/registry/src=/cargo', \
'--remap-path-prefix=$HOME/.cargo/git/checkouts=/cargo-git', '--remap-path-prefix=$HOME/.rustup=/rustup', \
'--remap-path-prefix=$(cd "$win/.." && pwd)=/youmo', '-Clink-arg=/PDBALTPATH:%_PDB%']"

build() {
    (cd "$win" && CARGO_INCREMENTAL=0 PATH="$win/target/tools:/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH" \
        cargo xwin build -q --locked --release --config "$remap" "$@") >&2
}

# cargo-xwin fetches no 32-bit libraries by itself, and would fetch the others anew with them
build_x86() {
    XWIN_ARCH=x86 XWIN_CACHE_DIR=${XWIN_CACHE_DIR:-$([ "$(uname)" = Darwin ] && echo "$HOME/Library/Caches" || echo "$HOME/.cache")/cargo-xwin}-x86 \
        build --target i686-pc-windows-msvc "$@"
}

# what the engine reads beside itself, into the folder $1
lend() {
    local name
    for name in emoji chaizi charinfo charlevels opencc auxcode; do
        cp "${ENGINE_DATA:-$win/../app/build/generated}/engine-$name/engine/"*.data "$1/" ||
            { echo "./gradlew :app:assembleDebug makes it, or set ENGINE_DATA" >&2; return 1; }
    done
    cp "$win/../app/src/main/host-assets/pkgdata/unicode/charselectdata" \
        "$win/../app/src/main/res/raw/"builtin_theme_*.theme "$1/"
}
# shellcheck source=win/tools/voice/sources.sh
. "$win/tools/voice/sources.sh"
