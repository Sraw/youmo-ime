/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.pinyin

/** A 模糊音 pair: either spelling also matches the other's syllables. Applies to a whole initial or final, not chained: with L_N and L_R, `n` does not reach `r`. */
enum class Fuzzy {
    Z_ZH,
    C_CH,
    S_SH,
    L_N,
    L_R,
    F_H,
    AN_ANG,
    EN_ENG,
    IN_ING,
    IAN_IANG,
    UAN_UANG,
    U_OU,

    /** lü and lu, nü and nu */
    V_U,
}
