/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.CANGJIE
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.ENGLISH
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SHUANGPIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.WUBI
import org.fcitx.fcitx5.android.engine.rs.TouchLibrary
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard.CUSTOM
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard.FULL
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard.KEYS18
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards.Chosen
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards.TABLE
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** What is stored and listed; 用在…'s ticks: OfferedLayoutsUseTest. */
class OfferedLayoutsTest {

    private val g18 = listOf("q", "we", "rt", "y", "u", "io", "p", "a", "sd", "fg", "h", "jk", "l;", "z", "xc", "v", "bn", "m")
    private val g14 = listOf("qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m")
    private val letters = CustomChoice("my-qwerty", "我的", "letters", "qwerty", tableKeys = "abcdefghijklmnopqrstuvwxyz;,.")
    private val k18 = CustomChoice("t1a2-k18", "薄荷 · 18 键", "grouped", "k18", g18)
    private val k14 = CustomChoice("my-k14", "14", "grouped", "k14", g14)
    private val all = listOf(letters, k18, k14)

    private fun offered(text: String) = OfferedLayouts.parse(text)!!

    @Test
    fun storedAsAHeadThenALineASlotAndReadBack() {
        val o = OfferedLayouts.NONE.with(PINYIN, "t1a2-k18").with(PINYIN, "my-qwerty").with(TABLE, "my-qwerty").with(ENGLISH, "my-qwerty")
        assertEquals("@1\npinyin t1a2-k18 my-qwerty\nenglish my-qwerty\ntable my-qwerty", o.serialize())
        assertEquals(o, offered(o.serialize()))
        assertEquals(listOf("my-qwerty"), o.of(TABLE))
        assertEquals("@1", OfferedLayouts.NONE.serialize())
        assertEquals(o, o.with(PINYIN, "my-qwerty"))
        assertEquals(o, o.without(SHUANGPIN, "my-qwerty"))
    }

    @Test
    fun nothingStoredIsNotNoneOn() {
        assertNull(OfferedLayouts.parse(null))
        assertNull("the copy's default", OfferedLayouts.parse(""))
        assertEquals(OfferedLayouts.NONE, offered("@1"))
        assertEquals(OfferedLayouts.NONE, offered("@1\n"))
    }

    @Test
    fun anIdNoFileCanHaveIsDroppedAndASlotOfALaterVersionKeptAsItWas() {
        val o = offered("@1\npinyin ../x my-k14  my-k14\nzhuyin z1\n\ncantonese")
        assertEquals(listOf("my-k14"), o.of(PINYIN))
        assertEquals("@1\npinyin my-k14\nzhuyin z1\ncantonese", o.serialize())
        assertEquals("@1\npinyin my-k14 my-qwerty\nzhuyin z1\ncantonese", o.with(PINYIN, "my-qwerty").serialize())
    }

    @Test
    fun aLaterHeadIsReadAsNoneStoredAndWrittenOverAtTheNextChange() {
        assertNull(OfferedLayouts.parse("@2\npinyin my-k14"))
        val chosen = Chosen(pinyin = CUSTOM, layouts = mapOf(PINYIN to "t1a2-k18"))
        val read = OfferedLayouts.read("@2\npinyin my-k14", chosen)
        assertEquals(listOf("t1a2-k18"), read.of(PINYIN))
        assertEquals("@1\npinyin t1a2-k18\nenglish my-qwerty", read.with(ENGLISH, "my-qwerty").serialize())
    }

    @Test
    @Uat("ST-226")
    fun anUpgradeKeepsEachInputMethodsCurrentOneAlone() {
        val chosen = Chosen(
            pinyin = CUSTOM,
            shuangpin = KEYS18,
            english = CUSTOM,
            table = CUSTOM,
            layouts = mapOf(PINYIN to "t1a2-k18", SHUANGPIN to "my-k14", ENGLISH to "my-qwerty", TABLE to "my-qwerty"),
        )
        val o = OfferedLayouts.read(null, chosen)
        assertEquals(listOf("t1a2-k18"), o.of(PINYIN))
        // 双拼 back on the app's keyboard: the layout it once chose is not kept
        assertEquals(emptyList<String>(), o.of(SHUANGPIN))
        assertEquals(listOf("my-qwerty"), o.of(ENGLISH))
        assertEquals(listOf("my-qwerty"), o.of(TABLE))
        assertEquals(OfferedLayouts.NONE, OfferedLayouts.read(null, Chosen()))
        assertEquals("one no file can have", OfferedLayouts.NONE, OfferedLayouts.read(null, Chosen(pinyin = CUSTOM, layouts = mapOf(PINYIN to "../x"))))
        // a stored one is read as it is, the current one listed all the same
        assertEquals(emptyList<String>(), OfferedLayouts.read("@1", chosen).of(PINYIN))
    }

    // first told with each table's own keyboard set, the tables' one lists its layout for every one of them
    @Test
    fun aTableOnALayoutOfItsOwnListsTheTablesOneToo() {
        val chosen = Chosen(table = CUSTOM, tables = mapOf(WUBI to CUSTOM, CANGJIE to CUSTOM), layouts = mapOf(TABLE to "my-qwerty", WUBI to "t1a2-k18", CANGJIE to "my-qwerty"))
        assertEquals("@1\ntable my-qwerty\nwubi my-qwerty t1a2-k18", OfferedLayouts.read(null, chosen).serialize())
    }

    // a library that did not load: what is stored stays as it is, and nothing is stored where nothing was
    @Test
    fun withoutTheLibraryNothingIsListedNorChanged() {
        TouchLibrary.answerInTests = { false }
        try {
            for (text in listOf("@1\npinyin my-k14", "@2\npinyin x", "", null)) {
                val o = OfferedLayouts.read(text, Chosen())
                assertEquals(emptyList<String>(), o.of(PINYIN))
                assertEquals(text.orEmpty(), o.with(PINYIN, "my-qwerty").withoutAnywhere("my-k14").serialize())
            }
        } finally {
            TouchLibrary.answerInTests = null
        }
    }

    @Test
    fun theListIsThoseOnAndTheCurrentOneInTheFilesOrder() {
        val o = OfferedLayouts.NONE.with(PINYIN, "my-k14").with(PINYIN, "my-qwerty")
        assertEquals(listOf(letters, k14), o.listed(PINYIN, Chosen(), all))
        // a stale backup's: the current one never hidden
        val current = Chosen(pinyin = CUSTOM, layouts = mapOf(PINYIN to "t1a2-k18"))
        assertEquals(all, o.listed(PINYIN, current, all))
        assertEquals(emptyList<CustomChoice>(), o.listed(ENGLISH, current, all))
        // the tables share one
        assertEquals(listOf(letters), OfferedLayouts.NONE.with(TABLE, "my-qwerty").listed(WUBI, Chosen(), all))
        // one whose file is gone is no more listed, yet kept on
        assertEquals(listOf(letters), o.listed(PINYIN, Chosen(), listOf(letters, k18)))
        assertEquals(listOf("my-k14", "my-qwerty"), o.of(PINYIN))
    }

    @Test
    fun aDeleteOrAFreshFileTurnsItOffEverywhere() {
        val o = OfferedLayouts.NONE.with(PINYIN, letters.id).with(ENGLISH, letters.id).with(TABLE, letters.id).with(PINYIN, k18.id)
        val gone = o.withoutAnywhere(letters.id)
        assertEquals(listOf(k18.id), gone.of(PINYIN))
        assertEquals("@1\npinyin ${k18.id}", gone.serialize())
        // the file new again under its id: in no list till 用在…
        assertEquals(emptyList<CustomChoice>(), gone.listed(ENGLISH, Chosen(english = FULL), all))
    }
}
