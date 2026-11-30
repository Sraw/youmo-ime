/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import org.fcitx.fcitx5.android.host.KeyStates as HostKeyStates
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** uat/10-tables.md's 笔画 cases: the 笔画 keyboard's keys (h s p n z, `*` 通配, `'` 分词) through the host on the app's data. */
class StrokeInputUatTest {

    private fun HostReplay.strokes(keys: String) {
        for (k in keys) {
            val c = when (k) {
                StrokeKeys.WILDCARD -> StrokeKeys.ANY
                StrokeKeys.SEPARATOR -> StrokeKeys.SPLIT
                else -> StrokeKeys.CHARS[Strokes.KEYS.indexOf(k)]
            }
            key(EngineReplay.symOf(Keyboard.strokeInputKey(c)), HostKeyStates.VIRTUAL)
        }
        pause()
    }

    @Test
    @Uat("TBL-63")
    fun aCharacterByItsStrokesAndTheTwoKeysIdleTypeThemselves() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        strokes("szhs")
        expectFirst("中")
        space()
        expectText("中")
        strokes("'*")
        expectText("中、*")
        // 重输 clears what is typed
        strokes("hs")
        assertTrue(candidates.isNotEmpty())
        key(EngineReplay.symOf(Keyboard.strokeInputKey(StrokeKeys.CLEAR)), HostKeyStates.VIRTUAL)
        pause()
        expectPreedit("")
        expectText("中、*")
        // 0 idle is 0; typing, each character's first candidate goes in before it, as with ，
        zero()
        expectText("中、*0")
        val before = text
        strokes("szhs'hhhh")
        zero()
        expectPreedit("")
        assertTrue(text, text.startsWith(before + "中") && text.endsWith("0") && text.length == before.length + 3)
    }

    private fun HostReplay.zero() {
        key(EngineReplay.symOf(Keyboard.STROKE_ZERO), HostKeyStates.VIRTUAL)
        pause()
    }

    @Test
    @Uat("TBL-64")
    fun aWordByTheFirstStrokesOfEachCharacter() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        strokes("szh'szh")
        expectFirst("中国")
        space()
        expectText("中国")
    }

    @Test
    @Uat("TBL-65")
    fun aStrokeNotKnownIsAWildcard() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        strokes("s*hs")
        assertTrue(candidates.take(SHOWN).toString(), "中" in candidates.take(SHOWN))
        pick("中")
        expectText("中")
    }

    @Test
    @Uat("TBL-66")
    fun aWordTypedACharacterAtATimeIsRememberedAndPinyinTypesIt() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        strokes("szhh")
        pick("日")
        strokes("hhsh")
        pick("王")
        expectText("日王")
        assertEquals(listOf("日王"), offer?.words.orEmpty().map { it.text })
        remember(0)
        expectText("日王")
        ime(InputMethodCatalog.PINYIN)
        type("riwang")
        assertTrue(candidates.take(SHOWN).toString(), "日王" in candidates.take(SHOWN))
    }

    private companion object {
        const val SHOWN = 10
    }
}
