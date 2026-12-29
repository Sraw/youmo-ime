/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** uat/06-pinyin.md PY-173's keyboards on the data: when an imported long sentence is offered. */
class LongImportsUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    private fun EngineReplay.importIt() =
        assertEquals(1, engines.importWords(sequenceOf("$IMPORTED cang mang de tian kong piao zhe yun"), "long.txt").imported)

    // 大千 has a symbol a key, as letters are: three syllables; the nine keys four
    @Test
    @Uat("PY-173")
    fun anImportedSentenceComesAfterThreeSyllablesOnDachenAndFourOnTheNineKeys() {
        with(EngineReplay()) {
            importIt()
            "ㄘㄤㄇㄤㄉㄜ".forEach { key(EngineReplay.symOf(Keyboard.zhuyinKey(it))) }
            pause()
            assertTrue("大千 ㄘㄤㄇㄤㄉㄜ: ${candidates.take(SHOWN)}", IMPORTED in candidates)
        }
        with(EngineReplay()) {
            importIt()
            type(EngineReplay.nineKeys("2264626433"))
            assertTrue("nine keys, three syllables: ${candidates.take(SHOWN)}", IMPORTED !in candidates)
            type(EngineReplay.nineKeys("84"))
            assertTrue("nine keys, four: ${candidates.take(SHOWN)}", IMPORTED in candidates)
        }
    }

    private companion object {
        const val IMPORTED = "苍茫的天空飘着云"
        const val SHOWN = 12
    }
}
