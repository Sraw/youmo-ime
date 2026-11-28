/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.STROKE
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** 笔画 through the engines: a word typed a character at a time remembered as the user's, and its 撤销. */
class EnginesStrokeInputTest : EnginesFixture() {

    // [c] by its strokes (a hardware keyboard's h s p n z), picked where it shows
    private fun Engines.char(strokes: String, c: String): Snapshot {
        val shown = type(STROKE, strokes).candidates
        val at = shown.indexOf(c)
        assertTrue("$c not in $shown", at >= 0)
        return onEvent(STROKE, EngineEvent.PICK, at)
    }

    private fun Engines.mine() = userWords().map { it.text }

    @Test
    fun theStrokesAreMadeAheadOfTheFirstKey() {
        ready(STROKE).use {
            assertTrue(loaded.toString(), InputMethodCatalog.STROKE_DATA in loaded)
        }
    }

    @Test
    fun aWordRememberedIsTheUsersAndItsUndoTakesItBackEvenAfterASwitch() {
        // 你 never ends an offered word; 拟 is in the dictionary alone
        strokes = Strokes.read("...\n你\tpsnpzsn\n好\tzphzsh\n拟\thshnpn\n".reader().buffered(), "stroke").build().toByteArray()
        // learning on: with no files nothing is learned, so nothing offered
        ready(STROKE, MemoryFiles()).use { e ->
            e.context(STROKE, "", started = true)
            assertEquals("好", e.char("zphzsh", "好").commit)
            val second = e.char("hshnpn", "拟")
            assertEquals("拟", second.commit)
            val offer = second.wordOffer
            assertNotNull(offer)
            val word = offer!!.words.single()
            assertEquals("好拟", word.text)
            e.onEvent(STROKE, EngineEvent.CHAR, Keyboard.REMEMBER, payload = Action.OfferShown(offer.id))
            val tapped = e.onEvent(STROKE, EngineEvent.CHAR, Keyboard.REMEMBER, payload = Action.Remember(offer.id, 0, "好拟"))
            assertEquals("好拟", tapped.remembered?.text)
            assertTrue("好拟" in e.mine())
            // pinyin types it now
            e.onEvent(PINYIN, EngineEvent.RESET, 0)
            assertTrue("好拟" in e.type(PINYIN, "haoni").candidates)
            e.onEvent(PINYIN, EngineEvent.RESET, 0)
            e.onEvent(PINYIN, EngineEvent.CHAR, Keyboard.REMEMBER, payload = Action.Unremember("好拟", word.code))
            assertFalse("好拟" in e.mine())
        }
    }
}
