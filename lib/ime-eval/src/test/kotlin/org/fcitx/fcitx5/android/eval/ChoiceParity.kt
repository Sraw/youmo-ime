/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards

/**
 * Made-up user layouts and what each input method chose, for the golden files of [KeyParity].
 * contract: read by lib/engine-rs/board/tests/keys/choices.rs.
 */
abstract class ChoiceParity(seed: Int) : KeyParity(seed) {
    protected fun one() = random.nextInt(2)

    /** id|family|base|groups|drawn|extras|stamp|pads. */
    protected fun choice(id: String = pick(IDS)): String {
        val groups = pick(GROUPS).let { if (random.nextInt(4) == 0) it.shuffled(random) else it }
        val pads = pick(listOf("", "full", "full", "full,phone", "phone"))
        val drawn = if (random.nextInt(6) > 0) 1 else 0
        return "$id|${pick(FAMILIES)}|${pick(BASES)}|${groups.joinToString(",")}|$drawn|${one()}|${random.nextInt(3)}|$pads"
    }

    protected fun custom(s: String): CustomChoice {
        val p = s.split('|')
        fun list(i: Int) = p[i].split(',').filter(String::isNotEmpty)
        return CustomChoice(p[0], "", p[1], p[2].ifEmpty { null }, list(3), p[4] == "1", p[5] == "1", p[6], list(7))
    }

    /** What the four chose, then their layouts. */
    protected fun chose(): List<String> {
        val kinds = ImKeyboard.entries.map { it.name } + List(6) { "CUSTOM" }
        return listOf(List(4) { pick(kinds) }.joinToString(" "), List(4) { pick(IDS + "-") }.joinToString(" "))
    }

    protected fun chosen(kinds: String, layouts: String, all: List<CustomChoice>): ImKeyboards.Chosen {
        val k = kinds.split(' ').map(ImKeyboard::valueOf)
        val ids = ImKeyboards.SLOTS.zip(layouts.split(' ')).filter { it.second != "-" }.toMap()
        return ImKeyboards.Chosen(k[0], k[1], k[2], k[3], ids, all.associateBy { it.id })
    }

    protected companion object {
        val SCHEMES = mapOf(
            "ZIRANMA" to ShuangpinScheme.ZIRANMA,
            "MICROSOFT" to ShuangpinScheme.MICROSOFT,
            "XIAOHE" to ShuangpinScheme.XIAOHE,
            "SHOUDAO" to ShuangpinScheme.SHOUDAO,
            "LUAN17" to ShuangpinScheme.LUAN17,
        )
        val IMS = listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.ENGLISH, InputMethodCatalog.WUBI, InputMethodCatalog.ERBI, InputMethodCatalog.STROKE, InputMethodCatalog.T9)
        val IDS = listOf("a", "b", "c", "d")
        val FAMILIES = listOf("letters", "letters", "nine", "nine", "grouped", "grouped", "grouped", "zhuyin", "zhuyin-nine", "luan17", "number", "symbols", "other")
        val BASES = listOf("", "qwerty", "k18", "k14", "nine", "luan17", "zhuyin", "zhuyin-nine", "number")
        val GROUPS = listOf(
            listOf("qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m"),
            listOf("q", "we", "rt", "y", "u", "io", "p", "a", "sd", "fg", "h", "jk", "l;", "z", "xc", "v", "bn", "m"),
            listOf("q w", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m"),
            listOf("wq", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m"),
            listOf("qwert", "yuiop", "asdf", "ghjkl", "zxcv", "bnm"),
            listOf("qw", "qw"),
            emptyList(),
        )
    }
}
