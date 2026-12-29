/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.pinyin

/** A 双拼 scheme by its [name] to the boards; which key types what is the engine's. */
class ShuangpinScheme private constructor(val name: String, private val semicolon: Boolean = false) {

    /** Whether [c] is a key of its: a letter, or the `;` of 微软. */
    fun types(c: Char): Boolean = c in 'a'..'z' || semicolon && c == ';'

    override fun equals(other: Any?) = other is ShuangpinScheme && name == other.name && semicolon == other.semicolon

    override fun hashCode() = name.hashCode()

    override fun toString() = name

    companion object {
        val ZIRANMA = ShuangpinScheme("ZIRANMA")
        val MICROSOFT = ShuangpinScheme("MICROSOFT", semicolon = true)
        val XIAOHE = ShuangpinScheme("XIAOHE")
        val SHOUDAO = ShuangpinScheme("SHOUDAO")
        val LUAN17 = ShuangpinScheme("LUAN17")

        /** One of the user's, by its [id]; the boards know it once the engine read its file (`RustSchemes.inUse`). */
        fun own(id: String, semicolon: Boolean) = ShuangpinScheme(id, semicolon)
    }
}
