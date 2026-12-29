/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters

/** The grouped keyboards, by their names in [InputMethodCatalog] (`engine-pinyin#keys` ...), and which one a code is of. */
object KeyedKeyboards {
    /** Sessions taking grouped keys' codes: nine-keys-kind keyboards. */
    val KEYED = setOf(
        InputMethodCatalog.PINYIN_KEYS, InputMethodCatalog.PINYIN_KEYS18, InputMethodCatalog.PINYIN_KEYS_OWN, InputMethodCatalog.T9,
        InputMethodCatalog.ZHUYIN_NINE, InputMethodCatalog.ZHUYIN,
        InputMethodCatalog.SHUANGPIN_KEYS18, InputMethodCatalog.SHUANGPIN_KEYS14, InputMethodCatalog.SHUANGPIN_KEYS_OWN, InputMethodCatalog.SHUANGPIN_NINE,
    )

    /** Null for none. */
    fun pinyinKeyed(c: Int): String? = when {
        c in Keyboard.CHAIZI_U -> Keyboard.chaiziSession(c).takeIf { pinyinsChaizi(c) }
        c in Keyboard.TAPS -> InputMethodCatalog.PINYIN_KEYS
        c in Keyboard.PINYIN_18 || c in Keyboard.TAPS_18 -> InputMethodCatalog.PINYIN_KEYS18
        c in Keyboard.PLACES || c in NineKeyLetters.CUSTOM_BLOCK -> InputMethodCatalog.PINYIN_KEYS_OWN
        c in Keyboard.ZHUYIN_NINE -> InputMethodCatalog.ZHUYIN_NINE
        c in Keyboard.ZHUYIN_FULL -> InputMethodCatalog.ZHUYIN
        c in Keyboard.PINYIN_NINE || c in Keyboard.LETTERS -> InputMethodCatalog.T9
        NineKeyLetters.ofCode(c) == NineKeyLetters.G14 -> InputMethodCatalog.PINYIN_KEYS
        else -> null
    }

    /** Null for none. */
    fun shuangpinKeyed(c: Int): String? = when {
        c in Keyboard.CHAIZI_U -> Keyboard.chaiziSession(c).takeUnless { pinyinsChaizi(c) }
        c in Keyboard.SHUANGPIN_14 || c in Keyboard.SHUANGPIN_TAPS -> InputMethodCatalog.SHUANGPIN_KEYS14
        c in Keyboard.SHUANGPIN_OWN || c in Keyboard.SHUANGPIN_PLACES -> InputMethodCatalog.SHUANGPIN_KEYS_OWN
        c in Keyboard.SHUANGPIN_TAPS_18 -> InputMethodCatalog.SHUANGPIN_KEYS18
        c in Keyboard.SHUANGPIN_TAPS_NINE -> InputMethodCatalog.SHUANGPIN_NINE
        else -> when (NineKeyLetters.ofCode(c)) {
            NineKeyLetters.G18 -> InputMethodCatalog.SHUANGPIN_KEYS18
            NineKeyLetters.NINE_SP -> InputMethodCatalog.SHUANGPIN_NINE
            else -> null
        }
    }

    /** Whether [CHAIZI_U][Keyboard.CHAIZI_U] code [c] is one of full pinyin's sessions, not 双拼's. */
    fun pinyinsChaizi(c: Int): Boolean = Keyboard.chaiziIm(c) == InputMethodCatalog.PINYIN
}
