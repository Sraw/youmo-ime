/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SHUANGPIN
import org.fcitx.fcitx5.android.engine.phrase.Chaizi
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 拆字 on the grouped keyboards (nine, 14, 18 keys, a layout's own groups; full pinyin and 双拼) through [Engines]: the key list's U, then the parts' keys. */
class EnginesChaiziAllKeyboardsTest : EnginesFixture() {

    init {
        chaizi = Chaizi.format(mapOf("niuniuniu" to listOf("犇"), "niuniu" to listOf("甲"), "miuniu" to listOf("乙"), "haohaohao" to listOf("好"))).toByteArray()
    }

    private class Board(val name: String, val im: String, val session: String, val keys: (String) -> List<Int>)

    private val scheme = ShuangpinScheme.ZIRANMA

    private fun sp(vararg syllables: String) = syllables.joinToString("") { checkNotNull(scheme.encode(Syllables.id(it))) }

    private fun cut(spelling: String) = spelling.chunked(3).toTypedArray()

    private val boards = listOf(
        Board("九键", PINYIN, InputMethodCatalog.T9) { s -> NineKeyLetters.STANDARD.typings(s).first().map(Keyboard::pinyinNineKey) },
        Board("14 键", PINYIN, InputMethodCatalog.PINYIN_KEYS) { s -> NineKeyLetters.G14.typings(s).first().map { it.code } },
        Board("18 键", PINYIN, InputMethodCatalog.PINYIN_KEYS18) { s -> NineKeyLetters.G18.typings(s).first().map(Keyboard::pinyin18Key) },
        Board("双拼 18 键", SHUANGPIN, InputMethodCatalog.SHUANGPIN_KEYS18) { s -> NineKeyLetters.G18.typings(sp(*cut(s))).first().map { it.code } },
        Board("双拼 14 键", SHUANGPIN, InputMethodCatalog.SHUANGPIN_KEYS14) { s -> NineKeyLetters.G14.typings(sp(*cut(s))).first().map(Keyboard::shuangpin14Key) },
        Board("双拼九键", SHUANGPIN, InputMethodCatalog.SHUANGPIN_NINE) { s -> NineKeyLetters.NINE_SP.typings(sp(*cut(s))).first().map { it.code } },
    )

    private fun Engines.press(im: String, codes: List<Int>): Snapshot = codes.map { onEvent(im, EngineEvent.CHAR, it) }.last()

    private fun Engines.u(b: Board) = onEvent(b.im, EngineEvent.CHAR, Keyboard.chaiziU(b.session))

    private fun noMarker(s: Snapshot) {
        assertFalse(s.toString(), NineKeyLetters.CHAIZI in s.commit || NineKeyLetters.CHAIZI in s.preedit || s.candidates.any { NineKeyLetters.CHAIZI in it })
    }

    @Uat("PY-176")
    @Test
    fun theKeyListsUOnEachGroupedKeyboardStartsChaiziAndTheKeysFindTheParts() {
        for (b in boards) {
            val engines = ready(b.im)
            val u = engines.u(b)
            assertTrue(b.name, u.handled)
            assertEquals(b.name, "U", u.preedit)
            assertEquals(b.name, "U", u.candidates.first())
            noMarker(u)
            val s = engines.press(b.im, b.keys("niuniuniu"))
            assertEquals(b.name + s.candidates, "犇", s.candidates.first())
            // several letters a key are unreadable: the parts' full pinyin shows
            assertEquals(b.name, "U niu niu niu", s.preedit)
            noMarker(s)
            val picked = engines.onEvent(b.im, EngineEvent.PICK, 0)
            assertEquals(b.name, "犇", picked.commit)
            engines.close()
        }
    }

    @Uat("PY-178")
    @Test
    fun enterPutsInUAndWhatItWouldOtherwiseNeverTheMarker() {
        for (b in boards) {
            val engines = ready(b.im)
            engines.u(b)
            engines.press(b.im, b.keys("niuniuniu"))
            val enter = engines.onEvent(b.im, EngineEvent.ENTER, 0)
            assertTrue(b.name + enter.commit, enter.commit.startsWith("U"))
            noMarker(enter)
            engines.onEvent(b.im, EngineEvent.RESET, 0)
            engines.u(b)
            val alone = engines.onEvent(b.im, EngineEvent.ENTER, 0)
            assertEquals(b.name, "U", alone.commit)
            engines.close()
        }
    }

    @Uat("PY-178")
    @Test
    fun backspaceTakesTheKeysThenTheUAndLeaves() {
        for (b in boards) {
            val engines = ready(b.im)
            engines.u(b)
            val keys = b.keys("niuniuniu")
            engines.press(b.im, keys)
            var s = engines.onEvent(b.im, EngineEvent.BACKSPACE, 0)
            repeat(keys.size - 1) { s = engines.onEvent(b.im, EngineEvent.BACKSPACE, 0) }
            assertEquals(b.name, "U", s.preedit)
            s = engines.onEvent(b.im, EngineEvent.BACKSPACE, 0)
            assertEquals(b.name, "", s.preedit)
            assertTrue(b.name, s.candidates.isEmpty())
            engines.close()
        }
    }

    @Uat("PY-178")
    @Test
    fun aUWhileTypingEndsTheInputAndGoesInAfterIt() {
        for (b in boards) {
            val engines = ready(b.im)
            engines.press(b.im, b.keys("niuniu"))
            val u = engines.u(b)
            assertTrue(b.name, u.handled)
            assertTrue(b.name + u.commit, u.commit.length > 1 && u.commit.endsWith("U"))
            assertEquals(b.name, "", u.preedit)
            noMarker(u)
            engines.close()
        }
    }

    @Uat("PY-178")
    @Test
    fun aSpaceOrDigitRightAfterUGoesInAfterIt() {
        for (b in boards) {
            val engines = ready(b.im)
            for (c in listOf(' ', '1', '7')) {
                engines.u(b)
                val after = engines.onEvent(b.im, EngineEvent.CHAR, c.code)
                assertEquals("${b.name} $c", "U", after.commit)
                assertFalse("${b.name} $c", after.handled)
                assertEquals("${b.name} $c", "", after.preedit)
            }
            engines.close()
        }
    }

    @Uat("PY-178")
    @Test
    fun aSyllableTakenOffTheBarKeepsThePartsSpeltWithIt() {
        // m and n share the nine keys' 6
        for (b in boards.take(1)) {
            val engines = ready(b.im)
            engines.u(b)
            val s = engines.press(b.im, b.keys("niuniu"))
            assertTrue(b.name + s.candidates, "甲" in s.candidates && "乙" in s.candidates)
            val at = s.syllables.indexOf("miu")
            assertTrue(b.name + s.syllables, at >= 0)
            val taken = engines.onEvent(b.im, EngineEvent.CHAR, Keyboard.syllableKey(at, s.syllablesId).code)
            assertEquals(b.name + taken.candidates, "乙", taken.candidates.first())
            assertFalse(b.name + taken.candidates, "甲" in taken.candidates)
            engines.close()
        }
    }

    @Test
    fun noSplitOutCharacterNorFallbackIsLearnedAndABlockedCharacterIsNotOffered() {
        for (b in boards) {
            val root = MemoryFiles()
            Engines(::load, root, warmUps = inPlace).use { e ->
                e.onEvent(b.im, EngineEvent.RESET, 0)
                e.u(b)
                e.press(b.im, b.keys("niuniuniu"))
                e.onEvent(b.im, EngineEvent.PICK, 0)
                // 好 is a dictionary word: the fallback puts U and it together, picked for itself
                e.u(b)
                e.press(b.im, b.keys("haohaohao"))
                val shown = e.candidates(b.im, 0, 10).map { it.text }
                val fallback = shown.indexOfFirst { it.startsWith("U") && it.length > 1 }
                assertTrue(b.name + shown, fallback >= 0)
                e.onEvent(b.im, EngineEvent.PICK, fallback)
                assertTrue(b.name + e.userWords(), e.userWords().none { it.text == "犇" || it.text.startsWith("U") })
                e.onEvent(b.im, EngineEvent.RESET, 0)
                e.u(b)
                // one with a reading, as blocks are filed
                val s = e.press(b.im, b.keys("haohaohao"))
                e.onEvent(b.im, EngineEvent.BLOCK, s.candidates.indexOf("好"))
                e.onEvent(b.im, EngineEvent.RESET, 0)
                e.u(b)
                assertFalse(b.name, "好" in e.press(b.im, b.keys("haohaohao")).candidates.takeWhile { !it.startsWith("U") })
            }
            assertFalse(b.name, root.all.values.any { NineKeyLetters.CHAIZI in String(it) })
        }
    }

    @Uat("PY-176")
    @Test
    fun withChaiziOffTheUIsTheLetter() {
        for (b in boards) {
            val engines = ready(b.im, settings = EngineSettings(chaizi = false))
            val u = engines.u(b)
            assertTrue(b.name, u.handled)
            assertEquals(b.name, "U", u.commit)
            assertEquals(b.name, "", u.preedit)
            engines.close()
        }
    }

    // 拆字's U is each grouped session's own code: never another input method's, never split as a tap
    @Test
    fun eachChaiziCodeGoesToItsOwnSession() {
        for (session in Keyboard.CHAIZI_SESSIONS) {
            val c = Keyboard.chaiziU(session)
            assertFalse(session, Keyboard.isTap(c))
            assertTrue(session, InputMethodCatalog.isCode(c))
            val pinyin = KeyboardPair.pinyinKeyed(c)
            val shuangpin = KeyboardPair.shuangpinKeyed(c)
            assertEquals(session, listOf(session), listOfNotNull(pinyin, shuangpin))
            assertTrue(session, InputMethodCatalog.readsCode(if (pinyin != null) PINYIN else SHUANGPIN, c))
            assertFalse(session, InputMethodCatalog.readsCode(if (pinyin != null) SHUANGPIN else PINYIN, c))
        }
    }

    // the keyboard names the session by its keys' codes: the same U list item is each grouped keyboard's own, English's none
    @Test
    fun aKeyboardsUIsTheCodeOfTheSessionItsKeysGoTo() {
        val own = checkNotNull(NineKeyLetters.ownOf(listOf("abcd", "efgh", "ijkl", "mnop", "qrst", "uvwx", "yz")))
        val rows = listOf(
            Triple(PINYIN, Keyboard.pinyinNineKey('2'), InputMethodCatalog.T9),
            Triple(PINYIN, NineKeyLetters.G14.codes.first().code, InputMethodCatalog.PINYIN_KEYS),
            Triple(PINYIN, Keyboard.pinyin18Key(NineKeyLetters.G18.codes.first()), InputMethodCatalog.PINYIN_KEYS18),
            Triple(PINYIN, own.codes.first().code, InputMethodCatalog.PINYIN_KEYS_OWN),
            Triple(SHUANGPIN, NineKeyLetters.G18.codes.first().code, InputMethodCatalog.SHUANGPIN_KEYS18),
            Triple(SHUANGPIN, Keyboard.shuangpin14Key(NineKeyLetters.G14.codes.first()), InputMethodCatalog.SHUANGPIN_KEYS14),
            Triple(SHUANGPIN, NineKeyLetters.NINE_SP.codes.first().code, InputMethodCatalog.SHUANGPIN_NINE),
        )
        for ((im, key, session) in rows) assertEquals(session, Keyboard.chaiziU(session), Keyboard.chaiziU(im, key))
        assertEquals(null, Keyboard.chaiziU(InputMethodCatalog.ENGLISH, Keyboard.pinyinNineKey('2')))
    }

    // a new field's first key, a switch of keyboard, and 双拼 before any keyed session is active all reach the U's own session
    @Test
    fun theUAfterAnotherGroupedKeyboardGoesToItsOwnSession() {
        for ((from, to) in listOf(boards[2] to boards[0], boards[0] to boards[1], boards[3] to boards[5])) {
            val engines = ready(from.im)
            engines.press(from.im, from.keys("niuniu"))
            engines.onEvent(from.im, EngineEvent.ENTER, 0)
            engines.onEvent(from.im, EngineEvent.RESET, 0)
            assertEquals(to.name, "U", engines.u(to).preedit)
            assertEquals(to.name, "犇", engines.press(to.im, to.keys("niuniuniu")).candidates.first())
            engines.close()
        }
    }

    @Test
    fun aLayoutsOwnGroupsFindThePartsByThem() {
        val own = listOf("abcd", "efgh", "ijkl", "mnop", "qrst", "uvwx", "yz")
        val letters = checkNotNull(NineKeyLetters.ownOf(own))
        val engines = ready(PINYIN, settings = EngineSettings(ownKeys = own))
        val b = Board("自定义", PINYIN, InputMethodCatalog.PINYIN_KEYS_OWN) { s -> letters.typings(s).first().map { it.code } }
        engines.u(b)
        assertEquals("犇", engines.press(PINYIN, b.keys("niuniuniu")).candidates.first())
        engines.close()
    }
}
