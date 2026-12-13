/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class StartInputMethodTest {

    private val shuangpin = InputMethodEntry("engine-shuangpin", "双拼", "", "双", "zh_CN")

    @Test
    fun anInputMethodAndItsSchemeReadBackAsWritten() {
        val kept = StartInputMethod.Kept(shuangpin, ShuangpinScheme.LUAN17)
        assertEquals(kept, StartInputMethod.encode(kept)?.let(StartInputMethod::decode))
        val pinyin = StartInputMethod.Kept(InputMethodEntry("engine-pinyin", "拼音", "", "拼", "zh_CN"), ShuangpinScheme.XIAOHE)
        assertEquals(pinyin, StartInputMethod.encode(pinyin)?.let(StartInputMethod::decode))
    }

    @Test
    fun aTornOrForeignTextIsNoneKept() {
        val text = StartInputMethod.encode(StartInputMethod.Kept(shuangpin, ShuangpinScheme.LUAN17))!!
        assertNull(StartInputMethod.decode(""))
        assertNull(StartInputMethod.decode(text.substringBeforeLast('\t')))
        // the placeholder's: no name
        assertNull(StartInputMethod.decode("\t（不可用）\t\t×\t\tXiaohe"))
        assertNull(StartInputMethod.decode(text.substringBeforeLast('\t') + "\tno-such-scheme"))
    }
}
