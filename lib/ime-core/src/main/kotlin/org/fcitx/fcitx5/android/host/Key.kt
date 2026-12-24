/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters

/** fcitx's modifier bits (`fcitx-utils/keysym.h`); the app's `KeyState` enum takes its values here. */
@Suppress("MagicNumber")
object KeyStates {
    const val SHIFT = 1
    const val CAPS_LOCK = 1 shl 1
    const val CTRL = 1 shl 2
    const val ALT = 1 shl 3
    const val NUM_LOCK = 1 shl 4
    const val MOD3 = 1 shl 5

    /** The same bit as Mod3. */
    const val HYPER = MOD3
    const val SUPER = 1 shl 6
    const val SUPER2 = 1 shl 26
    const val META = 1 shl 28
    const val VIRTUAL = 1 shl 29

    /** A swipe's or a long press's character. */
    const val PICKED = 1 shl 30
    const val CTRL_ALT_SHIFT = CTRL or ALT or SHIFT

    /** A key with any of these held is no plain one. */
    const val SIMPLE_MASK = CTRL_ALT_SHIFT or SUPER or SUPER2 or MOD3 or META
}

/** The keysyms the host's own logic names (`fcitx-utils/keysymgen.h`). */
@Suppress("MagicNumber")
object KeySyms {
    const val SPACE = 0x0020
    const val BACKSPACE = 0xff08
    const val TAB = 0xff09
    const val CLEAR = 0xff0b
    const val RETURN = 0xff0d
    const val ESCAPE = 0xff1b
    const val KP_SPACE = 0xff80
    const val KP_TAB = 0xff89
    const val KP_ENTER = 0xff8d
    const val KP_MULTIPLY = 0xffaa
    const val KP_0 = 0xffb0
    const val KP_9 = 0xffb9
    const val KP_EQUAL = 0xffbd
    const val DELETE = 0xffff
    const val LEFT = 0xff51
    const val PAGE_UP = 0xff55
    const val PAGE_DOWN = 0xff56
    const val KP_F1 = 0xff91

    /** Shift_L … Hyper_R but the locks: `Key::isModifier`'s. */
    val MODIFIERS = setOf(0xffe1, 0xffe2, 0xffe3, 0xffe4, 0xffe7, 0xffe8, 0xffe9, 0xffea, 0xffeb, 0xffec, 0xffed, 0xffee)

    private const val UNICODE_LAST = 0x0110ffff

    /** A keyboard's or the host's own character (a 14-key tap, a syllable picked, INK): no text a temp mode should type. */
    fun isPrivateUse(codePoint: Int): Boolean = Character.getType(codePoint) == Character.PRIVATE_USE.toInt()

    /** `Key::keySymToUnicode`, fcitx's check order: 0 for none. */
    @Suppress("CyclomaticComplexMethod", "ComplexCondition", "ReturnCount")
    fun toUnicode(sym: Int): Int {
        if (sym in 0x0020..0x007e || sym in 0x00a0..0x00ff) return sym
        if (sym == KP_SPACE) return SPACE
        if (sym in BACKSPACE..CLEAR || sym in KP_MULTIPLY..KP_9 || sym == RETURN || sym == ESCAPE ||
            sym == DELETE || sym == KP_TAB || sym == KP_ENTER || sym == KP_EQUAL
        ) {
            return sym and 0x7f
        }
        if (sym in 0x0100d800..0x0100dfff) return 0
        if (sym in UNICODE..UNICODE_LAST) return sym - UNICODE
        val pairs = KeySymUnicodeTable.PAIRS
        var min = 0
        var max = pairs.size / 2 - 1
        while (max >= min) {
            val mid = (min + max) / 2
            val at = pairs[mid * 2]
            when {
                at < sym -> min = mid + 1
                at > sym -> max = mid - 1
                else -> return pairs[mid * 2 + 1]
            }
        }
        return 0
    }

    /** Stable-sorted by code point and binary-searched as fcitx does, so a code point with several keysyms gets fcitx's (U+2500: 0x9f1). */
    private val byUnicode: IntArray by lazy {
        val pairs = KeySymUnicodeTable.PAIRS
        val order = (0 until pairs.size / 2).sortedBy { pairs[it * 2 + 1] } // stable
        IntArray(pairs.size).also { a ->
            order.forEachIndexed { i, p ->
                a[i * 2] = pairs[p * 2 + 1]
                a[i * 2 + 1] = pairs[p * 2]
            }
        }
    }

    private fun searchUnicode(code: Int): Int? {
        val tab = byUnicode
        var min = 0
        var max = tab.size / 2 - 1
        while (max >= min) {
            val mid = (min + max) / 2
            val at = tab[mid * 2]
            when {
                at < code -> min = mid + 1
                at > code -> max = mid - 1
                else -> return tab[mid * 2 + 1]
            }
        }
        return null
    }

    /** `Key::keySymFromUnicode`: surrogates, noncharacters and past U+10FFFF have none (0). */
    @Suppress("ComplexCondition", "ReturnCount")
    fun fromUnicode(code: Int): Int {
        if (code in 0x0020..0x007e || code in 0x00a0..0x00ff) return code
        if (code in (BACKSPACE and 0x7f)..(CLEAR and 0x7f) || code == (RETURN and 0x7f) || code == (ESCAPE and 0x7f)) {
            return code or 0xff00
        }
        if (code == (DELETE and 0x7f)) return DELETE
        if (code in 0xd800..0xdfff || code in 0xfdd0..0xfdef || code !in 0..0x10ffff || (code and 0xfffe) == 0xfffe) {
            return 0
        }
        return searchUnicode(code) ?: (code or UNICODE)
    }

    /** `Key::keySymFromString`: a `keynametable.h` name, else a fcitx 4 name, else a single character; 0 otherwise. */
    @Suppress("ReturnCount")
    fun fromString(name: String): Int {
        val t = KeySymNameTable
        val i = t.names.binarySearch(name)
        if (i >= 0) return t.nameSyms[i]
        val j = t.compatNames.binarySearch(name)
        if (j >= 0) return t.compatSyms[j]
        if (name.isNotEmpty() && name.codePointCount(0, name.length) == 1) {
            val c = name.codePointAt(0)
            if (c in 0xd800..0xdfff) return 0   // a lone surrogate is not valid UTF-8 there
            return if (c < 0x80) c else fromUnicode(c)
        }
        return 0
    }
}

object KeyCodes {
    /** A 14-key grouped key as one character (NineKeyLetters.G14). */
    val GROUPED = NineKeyLetters.G14_BLOCK

    /** 双拼's 18 keys' (NineKeyLetters.G18). */
    val G18 = NineKeyLetters.G18_BLOCK

    /** 九键双拼's digit keys and its `;` (NineKeyLetters.NINE_SP). */
    val NINE_SHUANGPIN = NineKeyLetters.NINE_SP_BLOCK

    /** Any private use character: the app drops such a key coming back unhandled rather than commit it. */
    fun isInternal(codePoint: Int): Boolean =
        KeySyms.isPrivateUse(codePoint)

    /** A C0 control or DEL but Tab and newline: a key handed back as one would put an invisible character in the field (Escape's U+001B). */
    fun isControl(codePoint: Int): Boolean =
        codePoint in 0..0x1F && codePoint != '\t'.code && codePoint != '\n'.code || codePoint == 0x7F
}
