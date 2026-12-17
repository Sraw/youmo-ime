/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.pinyin

/** A 双拼 scheme; which key types what is the engine's. [keys]: those it uses beside the letters (`;` in 微软). */
enum class ShuangpinScheme(private val keys: String = "") {
    ZIRANMA,
    MICROSOFT(";"),
    XIAOHE,
    SHOUDAO,
    LUAN17;

    fun types(c: Char): Boolean = c in 'a'..'z' || c in keys
}
