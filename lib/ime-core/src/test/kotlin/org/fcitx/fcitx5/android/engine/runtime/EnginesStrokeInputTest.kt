/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.STROKE
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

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
    fun theStrokesAreMadeAheadOfTheFirstKeyAndLetGoForAnotherInputMethod() {
        ready(STROKE).use { e ->
            assertTrue(loaded.toString(), InputMethodCatalog.STROKE_DATA in loaded)
            assertTrue(e.assets.strokeIndex()!!.warmed)
            val words = e.assets.strokeWords()!!
            assertTrue(words.built)
            e.type(STROKE, "zp")
            e.context(PINYIN, "")
            assertFalse(e.assets.strokesHeld)
            // the words let go are dropped, so build() makes nothing more (a making under way stopping: StrokeIndexTest)
            assertEquals(0, words.build())
            // made again on the way back, before a key
            e.context(STROKE, "")
            assertTrue(e.assets.strokeIndex()!!.warmed)
            assertTrue(e.assets.strokeWords()!!.built)
            assertEquals("好", e.type(STROKE, "zphzsh").candidates[0])
        }
    }

    @Test
    fun aWarmUpRunAfterSwitchingAwayMakesNothing() {
        val thread = Executors.newSingleThreadExecutor()
        val held = CountDownLatch(1)
        // the warm-ups wait behind this on their own thread, as on a first load behind pinyin's data
        thread.execute { held.await() }
        fun drained() = thread.submit {}.get(1, TimeUnit.MINUTES)
        try {
            Engines(::load, null, warmUps = thread).use { e ->
                e.onEvent(STROKE, EngineEvent.RESET, 0)
                e.context(STROKE, "")
                e.context(PINYIN, "")
                held.countDown()
                drained()
                assertFalse(e.assets.strokesHeld)
                // and back to 笔画: made again
                e.context(STROKE, "")
                drained()
                assertTrue(e.assets.strokesHeld)
                assertTrue(e.assets.strokeWords()!!.built)
            }
        } finally {
            held.countDown()
            thread.shutdown()
        }
    }

    @Test
    fun aHardwareKeyboardTypesStrokesAndTheWildcardAndSplitOnlyWhileTyping() {
        ready(STROKE).use { e ->
            fun hard(c: Char) = e.onEvent(STROKE, EngineEvent.HARD_CHAR, c.code)
            // idle ' and * are the app's to type
            assertFalse(hard('\'').handled)
            assertFalse(hard('*').handled)
            hard('z')
            hard('p')
            assertEquals("乛丿＊", hard('*').preedit)
            assertEquals("乛丿＊'", hard('\'').preedit)
            // Enter puts in the strokes as shown
            assertEquals("乛丿＊'", e.onEvent(STROKE, EngineEvent.ENTER, 0).commit)
            hard('p')
            assertEquals("", e.onEvent(STROKE, EngineEvent.ESCAPE, 0).preedit)
            // a letter no stroke: the first candidate in, the letter the app's
            "zphzsh".forEach(::hard)
            val ended = hard('a')
            assertEquals("好", ended.commit)
            assertFalse(ended.handled)
        }
    }

    @Test
    @Uat("TBL-63")
    fun theScreensZeroEndsTheInputEachPartsFirstGoingInBeforeIt() {
        ready(STROKE).use { e ->
            fun key(code: Int) = e.onEvent(STROKE, EngineEvent.CHAR, code)
            fun stroked(keys: String) = keys.map { key(Keyboard.strokeInputKey(StrokeKeys.CHARS[Strokes.KEYS.indexOf(it)])) }.last()
            val idle = key(Keyboard.STROKE_ZERO)
            assertEquals("0", idle.commit)
            assertTrue(idle.handled)
            // two parts, the second led by 通配 so no word is composed: each part's first, then 0; never a digit picking the tenth
            stroked("zphzsh")
            key(Keyboard.strokeInputKey(StrokeKeys.SPLIT))
            key(Keyboard.strokeInputKey(StrokeKeys.ANY))
            val typing = stroked("snpzsn")
            assertTrue(typing.preedit, "'" in typing.preedit)
            val ended = key(Keyboard.STROKE_ZERO)
            assertEquals("好你0", ended.commit)
            assertEquals("", ended.preedit)
            assertTrue(ended.handled)
            // the code is 笔画's alone: another input method behind a switch drops it
            assertTrue(InputMethodCatalog.readsCode(STROKE, Keyboard.STROKE_ZERO))
            assertFalse(InputMethodCatalog.readsCode(PINYIN, Keyboard.STROKE_ZERO))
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
