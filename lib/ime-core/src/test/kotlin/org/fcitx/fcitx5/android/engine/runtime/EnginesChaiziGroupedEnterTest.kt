/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.data.syl
import org.fcitx.fcitx5.android.engine.phrase.Chaizi
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** After a grouped keyboard's 拆字 U: what Enter puts in, what is learned, and the marker never anywhere but the input. */
class EnginesChaiziGroupedEnterTest : EnginesFixture() {

    init {
        pinyin = PinyinDataBuilder()
            .unigram("<unk>", -7f, 0f)
            .unigram("年", -2f, 0f).entry("年", syl("nian"))
            .unigram("盘", -3f, 0f).entry("盘", syl("pan"))
            .unigram("U盘", -3f, 0f).entry("U盘", syl("U", "pan"))
            .build().toByteArray()
        // spelt otherwise than the keys read: m and n share the nine keys' 6, b and n the 14 and 18 keys' bn
        chaizi = Chaizi.format(mapOf("miannian" to listOf("丙"), "biannian" to listOf("乙"))).toByteArray()
    }

    private class Board(val name: String, val session: String, val parts: String, val keys: (String) -> List<Int>)

    private val boards = listOf(
        Board("九键", InputMethodCatalog.T9, "miannian") { s -> NineKeyLetters.STANDARD.typings(s).first().map(Keyboard::pinyinNineKey) },
        Board("14 键", InputMethodCatalog.PINYIN_KEYS, "biannian") { s -> NineKeyLetters.G14.typings(s).first().map { it.code } },
        Board("18 键", InputMethodCatalog.PINYIN_KEYS18, "biannian") { s -> NineKeyLetters.G18.typings(s).first().map(Keyboard::pinyin18Key) },
    )

    private fun Engines.press(codes: List<Int>) = codes.map { onEvent(PINYIN, EngineEvent.CHAR, it) }.last()

    private fun Engines.u(b: Board) = onEvent(PINYIN, EngineEvent.CHAR, Keyboard.chaiziU(b.session))

    private fun marked(dir: MemoryFiles) = NineKeyLetters.CHAIZI in records(dir).toString() || dir.all.values.any { NineKeyLetters.CHAIZI in String(it) }

    @Uat("PY-178")
    @Test
    fun enterPutsInUThenWhatItPutsInForTheSameKeysWithoutIt() {
        for (b in boards) {
            val engines = ready(PINYIN)
            val without = engines.press(b.keys(b.parts)).let { engines.onEvent(PINYIN, EngineEvent.ENTER, 0).commit }
            engines.onEvent(PINYIN, EngineEvent.RESET, 0)
            engines.u(b)
            val s = engines.press(b.keys(b.parts))
            // the parts' spelling shows, not the keys' reading
            assertEquals(b.name + s.candidates, s.preedit.replace(" ", ""), "U" + b.parts)
            assertEquals(b.name, "U$without", engines.onEvent(PINYIN, EngineEvent.ENTER, 0).commit)
            assertEquals(b.name, "niannian", without)
            engines.close()
        }
    }

    @Uat("PY-178")
    @Test
    fun aDictionaryWordAfterUIsLearnedWhatTheFallbackPutTogetherIsNotNorTheMarker() {
        for (b in boards) {
            val dir = MemoryFiles()
            Engines(::load, dir, warmUps = inPlace).use { e ->
                e.onEvent(PINYIN, EngineEvent.RESET, 0)
                e.u(b)
                val shown = e.press(b.keys("pan")).candidates
                assertEquals(b.name, "U盘", e.onEvent(PINYIN, EngineEvent.PICK, shown.indexOf("U盘")).commit)
                e.u(b)
                val made = e.press(b.keys("niannian")).candidates
                assertEquals(b.name, "U年年", e.onEvent(PINYIN, EngineEvent.PICK, made.indexOf("U年年")).commit)
                e.u(b)
                e.press(b.keys(b.parts))
                assertTrue(b.name, e.onEvent(PINYIN, EngineEvent.ENTER, 0).commit.startsWith("U"))
            }
            val learned = records(dir).toString()
            assertTrue(b.name + learned, "U盘" in learned)
            assertFalse(b.name + learned, "U年" in learned)
            assertFalse(b.name + learned, marked(dir))
        }
    }

    // only the key list's U (its own code) enters 拆字: the marker typed as itself (a user's list item) is the app's
    @Test
    fun theMarkerTypedAsItselfIsNoChaizi() {
        val engines = ready(PINYIN)
        val b = boards.first()
        engines.press(b.keys("n"))
        engines.onEvent(PINYIN, EngineEvent.BACKSPACE, 0)
        val raw = engines.onEvent(PINYIN, EngineEvent.CHAR, NineKeyLetters.CHAIZI.code)
        assertFalse(raw.handled)
        assertEquals("", raw.preedit)
        assertEquals("U", engines.u(b).preedit)
        engines.close()
    }

    // mid-composition it ends the typing as any other char would: the first candidate goes in and the marker to the app
    @Test
    fun theMarkerTypedAsItselfWhileComposingPutsInTheFirstCandidate() {
        val engines = ready(PINYIN)
        val first = engines.press("64".map(Keyboard::pinyinNineKey)).candidates.first()
        val raw = engines.onEvent(PINYIN, EngineEvent.CHAR, NineKeyLetters.CHAIZI.code)
        assertEquals(first, raw.commit)
        assertFalse(raw.handled)
        assertEquals("", raw.preedit)
        engines.close()
    }
}
