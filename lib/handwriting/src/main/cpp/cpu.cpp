/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
#include <jni.h>

#include <cstdint>
#if defined(__linux__)
#include <sched.h>
#endif
#if defined(__aarch64__)
#include <sys/auxv.h>

// in the file built with +dotprod
int32_t sdot16(const int8_t *a, const int8_t *b);
#endif

namespace {

// CpuNative.SDOT_*
[[maybe_unused]] constexpr jint SdotPassed = 0, SdotElsewhere = 1, SdotFailed = 2;

} // namespace

extern "C"
JNIEXPORT jlongArray JNICALL
Java_org_fcitx_fcitx5_android_core_NativeCpu_hwcaps(JNIEnv *env, jobject) {
    // zeros off arm64: x86's AT_HWCAP is CPUID's bits, which would read as ARM features
    jlong caps[2] = {0, 0};
#if defined(__aarch64__)
    caps[0] = static_cast<jlong>(getauxval(AT_HWCAP));
    caps[1] = static_cast<jlong>(getauxval(AT_HWCAP2));
#endif
    jlongArray out = env->NewLongArray(2);
    if (out) env->SetLongArrayRegion(out, 0, 2, caps);
    return out;
}

extern "C"
JNIEXPORT jlong JNICALL
Java_org_fcitx_fcitx5_android_core_NativeCpu_affinityGet(JNIEnv *, jobject) {
    cpu_set_t set;
    CPU_ZERO(&set);
    if (sched_getaffinity(0, sizeof set, &set) != 0) return 0;
    jlong mask = 0;
    for (int c = 0; c < 64; c++)
        if (CPU_ISSET(c, &set)) mask |= jlong{1} << c;
    return mask;
}

extern "C"
JNIEXPORT jlong JNICALL
Java_org_fcitx_fcitx5_android_core_NativeCpu_affinitySet(JNIEnv *, jobject, jlong mask) {
    cpu_set_t set;
    CPU_ZERO(&set);
    for (int c = 0; c < 64; c++)
        if ((static_cast<uint64_t>(mask) >> c) & 1u) CPU_SET(c, &set);
    return sched_setaffinity(0, sizeof set, &set) == 0 ? 0 : -1;
}

extern "C"
JNIEXPORT jint JNICALL
Java_org_fcitx_fcitx5_android_core_NativeCpu_sdotSelfTest(JNIEnv *, jobject, jint cpu) {
#if defined(__aarch64__)
    // a kernel isolating cores (core_ctl) may run a thread pinned to one elsewhere: then that core is untested
    if (sched_getcpu() != cpu) return SdotElsewhere;
    int8_t a[16], b[16];
    int32_t expected = 0;
    for (int i = 0; i < 16; i++) {
        // from cpu, so nothing is known at build time; the extremes included
        a[i] = static_cast<int8_t>(i == 0 ? INT8_MIN : (i * 37 + cpu * 11) % 256 - 128);
        b[i] = static_cast<int8_t>(i == 1 ? INT8_MAX : (i * 53 + cpu * 7 + 3) % 256 - 128);
        expected += static_cast<int32_t>(a[i]) * b[i];
    }
    int32_t got = sdot16(a, b);
    if (got != expected) return SdotFailed;
    return sched_getcpu() == cpu ? SdotPassed : SdotElsewhere;
#else
    (void)cpu;
    return SdotFailed;
#endif
}
