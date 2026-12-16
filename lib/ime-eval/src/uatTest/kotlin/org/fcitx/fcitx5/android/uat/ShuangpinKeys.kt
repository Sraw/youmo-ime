/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme

/** What a 双拼 user is taught to press for each syllable: engine-data/shuangpin.tsv (the engine's, checked by youmo-dict's tests). */
object ShuangpinKeys {
    private val rows: Map<String, List<String>> by lazy {
        checkNotNull(javaClass.getResourceAsStream("/engine-data/shuangpin.tsv")).bufferedReader().useLines { lines ->
            lines.filter { !it.startsWith("#") }.map { it.split('\t') }.associate { it[0] to it.drop(1) }
        }
    }

    fun of(scheme: ShuangpinScheme, syllable: String): String =
        rows.getValue(syllable)[scheme.ordinal].also { check(it != "-") { "$scheme has no keys for $syllable" } }

    /** Every syllable's, in their order. */
    fun all(scheme: ShuangpinScheme): List<String> = rows.values.map { it[scheme.ordinal] }.filter { it != "-" }

    /** [spelling] cut into two to four syllables, longer ones first (xian, not xi an); null if it does not cut so. */
    fun cut(spelling: String): List<String>? {
        fun cut(at: Int, so: List<String>): List<String>? = when {
            at == spelling.length -> so.takeIf { it.size >= 2 }
            so.size == 4 -> null
            else -> (minOf(spelling.length, at + 6) downTo at + 1).firstNotNullOfOrNull { to ->
                spelling.substring(at, to).takeIf { it in rows }?.let { cut(to, so + it) }
            }
        }
        return cut(0, emptyList())
    }
}
