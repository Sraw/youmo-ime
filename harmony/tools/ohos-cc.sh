#!/bin/sh
# The linker cargo uses for aarch64-unknown-linux-ohos: the OpenHarmony SDK's clang with its musl sysroot.
# DEVECO_SDK_HOME: the SDK DevEco Studio ships (…/Contents/sdk); the default is DevEco Studio's own.
sdk="${DEVECO_SDK_HOME:-/Applications/DevEco-Studio.app/Contents/sdk}/default/openharmony/native"
exec "$sdk/llvm/bin/clang" --target=aarch64-linux-ohos --sysroot="$sdk/sysroot" -D__MUSL__ "$@"
