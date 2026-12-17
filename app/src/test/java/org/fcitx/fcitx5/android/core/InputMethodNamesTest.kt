/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.content.Context
import io.mockk.every
import io.mockk.mockk
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.WUBI_98
import org.junit.Assert.assertEquals
import org.junit.Test

/** An input method renamed or added in the engine must not fall back to fcitx's Chinese name. */
class InputMethodNamesTest {

    // the app's resources are not on the test classpath: any string id reads as its own number
    private val context = mockk<Context> {
        every { getString(any()) } answers { "#${firstArg<Int>()}" }
    }

    @Test
    fun everyInputMethodOfTheAppHasANameOfItsOwn() {
        val ids = listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.T9, InputMethodCatalog.ENGLISH) + InputMethodCatalog.TABLES.keys + WUBI_98 +
            // a grouped keyboard's session, named where a setting is not for it
            listOf(InputMethodCatalog.PINYIN_KEYS, InputMethodCatalog.SHUANGPIN_KEYS18, InputMethodCatalog.SHUANGPIN_NINE)
        assertEquals(emptyList<String>(), ids.filter { InputMethodNames.of(context, it, fallback = "") == "" })
    }

    @Test
    fun oneTheAppDoesNotKnowKeepsFcitxsName() {
        assertEquals("Unicode", InputMethodNames.of(context, "unicode", "Unicode"))
    }
}
