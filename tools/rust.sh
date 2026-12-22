# sourced (sh, bash), with repo set to the repository's root: the Rust that lib/engine-rs/rust-toolchain.toml pins, first on
# the PATH, and CARGO its cargo; says which it is. A toolchain's own cargo does not read that file, so what answers is asked.
# CARGO: another place's cargo (rustup's proxy, say); it has to be the pinned version all the same.
rust_pinned=$(sed -n 's/^channel = "\([0-9.]*\)"$/\1/p' "$repo/lib/engine-rs/rust-toolchain.toml")
[ -n "$rust_pinned" ] || { echo "no channel in lib/engine-rs/rust-toolchain.toml" >&2; exit 1; }
case ${CARGO:-} in
  */*) PATH=$(dirname "$CARGO"):$PATH ;;
  *)
    for rust_bin in "${RUSTUP_HOME:-$HOME/.rustup}/toolchains/$rust_pinned"-*/bin; do
      if [ -x "$rust_bin/cargo" ]; then PATH=$rust_bin:$PATH; fi
    done ;;
esac
# after what is there: cargo-ndk's and rustup's places
PATH=$PATH:$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin
CARGO=${CARGO:-cargo}
rust_found=$(cd "$repo/lib/engine-rs" && "${RUSTC:-rustc}" --version 2>/dev/null && "$CARGO" --version 2>/dev/null) || true
if [ "$(echo "$rust_found" | awk '{ print $1, $2 }')" != "rustc $rust_pinned
cargo $rust_pinned" ]; then
  echo "Rust $rust_pinned is wanted (lib/engine-rs/rust-toolchain.toml), found: ${rust_found:-none}" >&2
  echo "rustup toolchain install $rust_pinned" >&2
  exit 1
fi
echo "Rust $rust_pinned: $(command -v "${RUSTC:-rustc}")" >&2
export PATH CARGO

# <target>...: their standard libraries are there
rust_targets() {
  for rust_target; do
    [ -d "$(cd "$repo/lib/engine-rs" && "${RUSTC:-rustc}" --print sysroot)/lib/rustlib/$rust_target" ] ||
      { echo "no Rust standard library for $rust_target: rustup target add --toolchain $rust_pinned $rust_target" >&2; exit 1; }
  done
}

# No path of this machine in what is built from here on, since a panic's place and an assert name their source file; a kept
# symbol's file reads /youmo/lib/engine-rs/... The last that fits is taken. NO_PATHS_C: the same for a clang run apart.
# Rust's are in cargo's encoded form, since a path may have a space; cargo then reads no RUSTFLAGS, so they go along.
no_paths() {
  NO_PATHS_C="" rust_end=$(printf '\037') rust_flags=${CARGO_ENCODED_RUSTFLAGS:-}
  [ -n "$rust_flags" ] || for rust_name in ${RUSTFLAGS:-}; do rust_flags="$rust_flags${rust_flags:+$rust_end}$rust_name"; done
  for rust_name in "$HOME=/build" "${CARGO_HOME:-$HOME/.cargo}=/cargo" "${RUSTUP_HOME:-$HOME/.rustup}=/rustup" "$repo=/youmo"; do
    NO_PATHS_C="$NO_PATHS_C -ffile-prefix-map=$rust_name"
    rust_flags="$rust_flags${rust_flags:+$rust_end}--remap-path-prefix=$rust_name"
  done
  export CARGO_ENCODED_RUSTFLAGS="$rust_flags" CFLAGS="${CFLAGS:-}$NO_PATHS_C"
}
