/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.rs.ffi.RsQuickPhraseEntry
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.KeyStates as HostKeyStates
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** uat/11-quick-unicode.md's cases over the user's own entries. */
class QuickPhraseUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    private val gh = RsQuickPhraseEntry("gh", "https://github.com/Sraw/youmo-ime", "", "", false)
    private val addr = RsQuickPhraseEntry("addr", "北京市海淀区\n3 号楼 502", "", "", false)
    private val invoice = RsQuickPhraseEntry("fp", "发票", "", "", false)

    private fun replay(im: String = InputMethodCatalog.PINYIN, vararg mine: RsQuickPhraseEntry = arrayOf(gh, addr)) =
        HostReplay(im = im, quickPhrases = mine.toList())

    private fun HostReplay.pressed(sym: Int, states: Int = 0) = core.sendKey(sym, states).also { pause() }

    @Test
    @Uat("QU-10")
    fun nothingTypedListsMineInOrderOfUseThenAdd() = with(replay()) {
        quick()
        val first = page
        assertEquals("$first", 3, first.size)
        assertTrue("$first", first[0].startsWith("https://github") && first[1] == "北京市海淀区⏎")
        assertEquals("+ Add", first[2])
        assertEquals("", preedit)
        pickShown(1)
        expectText(addr.content)
        quick()
        assertEquals(listOf(first[1], first[0], first[2]), page)
    }

    @Test
    @Uat("QU-11")
    fun theNineAndTheFourteenKeysFindAKeyByItsLetters() {
        with(replay()) {
            quick()
            pinyinNine("44")
            assertEquals("44", preedit)
            assertTrue("$shown", shown[0].endsWith(" gh") && shown[1].endsWith(" hi"))
            space()
            expectText(gh.content)
        }
        // the user's letters: 4 has no g
        with(replay()) {
            engines.settings = engines.settings.copy(nineKeys = checkNotNull(NineKeyLetters.parse("abcg,def,hi,jkl,mno,pqrs,tuv,wxyz")))
            quick()
            pinyinNine("24")
            assertTrue("$shown", shown[0].endsWith(" gh"))
        }
        with(replay()) {
            quick()
            val gh14 = NineKeyLetters.G14.key('g')
            key(EngineReplay.symOf(Keyboard.tapKey(gh14, 0.1f)))
            key(EngineReplay.symOf(Keyboard.tapKey(gh14, 0.9f)))
            pause()
            assertTrue("$shown", shown[0].endsWith(" gh"))
        }
    }

    @Test
    @Uat("QU-13")
    fun inAPasswordFieldTheOrderIsNotKept() = with(replay()) {
        focus("", EngineReplay.Field.PASSWORD)
        quick()
        val first = page
        pickShown(1)
        expectText(addr.content)
        quick()
        assertEquals(first, page)
    }

    @Test
    @Uat("QU-14")
    fun withTheHabitsOffNoneOfMineIsShown() = with(replay()) {
        engines.learning(null, LearningOp.UseHabits(false))
        quick()
        assertEquals(emptyList<String>(), page)
        type("gh")
        assertEquals(emptyList<String>(), page)
        backspace(2)
        type("hi")
        assertTrue("$shown", shown.isNotEmpty())
    }

    @Test
    @Uat("QU-22")
    fun aSpaceWithNothingTypedTakesTheEntryLitElseIsASpace() = with(replay()) {
        assertTrue(pressed(GRAVE, HostKeyStates.SUPER))
        pressed(EngineReplay.TAB)
        pressed(EngineReplay.SPACE)
        expectText(gh.content)
        pressed(GRAVE, HostKeyStates.SUPER)
        hardware(EngineReplay.SPACE)
        expectText(gh.content + " ")
        assertEquals("", row)
    }

    @Test
    @Uat("QU-23")
    fun underTraditionalOutputMineGoesInAsItIs() = with(replay(mine = arrayOf(invoice))) {
        toggle("chttrans")
        type("fapiao")
        assertEquals("發票", page.first())
        backspace(6)
        quick()
        type("fp")
        assertEquals("发票", page.first())
        val learned = UatEngines.learningRecord()
        pickShown(0)
        expectText("发票")
        assertEquals("predictions", emptyList<String>(), page)
        assertArrayEquals("learned", learned, UatEngines.learningRecord())
    }

    @Test
    @Uat("QU-28")
    fun strokesZeroIsZeroInQuickInputAndUnicode() {
        val zero = EngineReplay.symOf(Keyboard.STROKE_ZERO)
        with(replay(InputMethodCatalog.STROKE)) {
            quick()
            key(zero)
            pause()
            assertEquals("0", preedit)
        }
        with(replay(InputMethodCatalog.STROKE)) {
            unicode()
            key(zero)
            pause()
            assertTrue(row, row.endsWith("0"))
        }
    }

    @Test
    @Uat("HK-38")
    fun superSemicolonOpensItAndEscapeLeaves() = with(replay()) {
        assertTrue(pressed(SEMICOLON, HostKeyStates.SUPER))
        assertTrue(row, row.isNotEmpty())
        type("s")
        assertTrue("$page", page.isNotEmpty())
        pressed(EngineReplay.ESCAPE)
        assertEquals("", row)
        expectText("")
    }

    private companion object {
        const val GRAVE = 0x60
        const val SEMICOLON = 0x3b
    }
}
