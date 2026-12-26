/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Every code a keyboard sends is internal, so the app never commits one handed back. */
class KeyCodesTest {

    @Test
    fun everyKeyboardCodeIsInternal() {
        val codes = listOf(
            KeyCodes.GROUPED, KeyCodes.G18, NineKeyLetters.NINE_SP_BLOCK, Keyboard.TAPS, Keyboard.TAPS_18, Keyboard.SHUANGPIN_TAPS, Keyboard.SHUANGPIN_TAPS_18, Keyboard.SHUANGPIN_TAPS_NINE, Keyboard.LETTERS,
            Keyboard.NINE_DIGITS, Keyboard.NINE_LETTERS, Keyboard.INK..Keyboard.LOOKUP, Keyboard.STROKES,
            Keyboard.KEYED_CODES,
            Keyboard.SYLLABLES.first.code..Keyboard.SYLLABLES.last.code,
        )
        for (range in codes) for (c in range) assertTrue("U+%X".format(c), KeyCodes.isInternal(c))
        // every grouped keyboard's code, the 18 keys' and the nine keys' 双拼's too
        for (keys in listOf(NineKeyLetters.G14, NineKeyLetters.G18, NineKeyLetters.NINE_SP)) {
            for (c in keys.codes) assertTrue("U+%X".format(c.code), KeyCodes.isInternal(c.code))
        }
    }

    @Test
    fun textIsNot() {
        for (c in "an好⒈⒑①Ⓐ ".codePoints().toArray()) assertFalse("U+%X".format(c), KeyCodes.isInternal(c))
        assertFalse(KeyCodes.isInternal(0x249B))
        assertFalse(KeyCodes.isInternal(0x24B6))
        assertFalse(KeyCodes.isInternal("😀".codePointAt(0)))
    }

    @Test
    fun controlsButTabAndNewlineAreNeverTyped() {
        for (c in listOf(0x00, 0x08, 0x0D, 0x1B, 0x1F, 0x7F)) assertTrue("U+%X".format(c), KeyCodes.isControl(c))
        for (c in "\t\n a好~".codePoints().toArray()) assertFalse("U+%X".format(c), KeyCodes.isControl(c))
        assertFalse(KeyCodes.isControl(0x80))
    }
}
