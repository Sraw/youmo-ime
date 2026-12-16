/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
// built with +dotprod and called only where SDOT was found: elsewhere its instructions are SIGILL
#if defined(__aarch64__)
#include <arm_neon.h>

int32_t sdot16(const int8_t *a, const int8_t *b);

// out of line, so the self-test's SDOT runs on the core it was pinned to and is not folded away
__attribute__((noinline)) int32_t sdot16(const int8_t *a, const int8_t *b) {
    return vaddvq_s32(vdotq_s32(vdupq_n_s32(0), vld1q_s8(a), vld1q_s8(b)));
}
#endif
