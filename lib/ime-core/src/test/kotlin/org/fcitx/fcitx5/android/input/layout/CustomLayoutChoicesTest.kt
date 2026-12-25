/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.layout

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.fcitx.fcitx5.android.scene.layout.TableKeys
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

// a user layout read to be drawn: what the keyboard options make of it
class CustomLayoutChoicesTest {

    private val dir = File(CustomLayoutFilesTest.LAYOUTS)
    private val boards = dir.listFiles()!!.filter { it.name.endsWith(".xml") }.associate { it.name.removeSuffix(".xml") to it.readText() }
    private val sources = LayoutCheck.Sources(boards - "grouped-bottom", boards.filterKeys { it == "grouped-bottom" })

    private fun own(id: String) = boards.getValue(id).replaceFirst("id=\"$id\"", "id=\"my-$id\" based-on=\"$id\"")

    private fun read(text: String) = CustomLayoutChoices.of(LayoutImport.layout(text)!!, sources, "0.6.1", "1-2")

    @Test
    fun theAppsBoardsMadeOnesOwnAreDrawnAsWhatTheyAre() {
        val qwerty = read(own("qwerty")).choice
        assertTrue(qwerty.drawn)
        assertEquals("letters", qwerty.family)
        assertEquals("qwerty", qwerty.basedOn)
        assertEquals("1-2", qwerty.stamp)
        assertEquals(TableKeys.TABLES.keys.toList(), TableKeys.TABLES.keys.filter { ImKeyboards.usable(it, qwerty, ShuangpinScheme.ZIRANMA) })
        val k18 = read(own("k18")).choice
        assertEquals(NineKeyLetters.G18.tag().split(','), k18.groups)
        assertEquals(ImKeyboard.KEYS18, ImKeyboards.groupedAs(k18))
        assertEquals(ImKeyboard.KEYS14, ImKeyboards.groupedAs(read(own("k14")).choice))
        assertEquals(ImKeyboard.NINE_KEYS, ImKeyboards.baseOf(read(own("nine")).choice))
    }

    @Test
    @Uat("KB-495")
    fun aTableIsTypedOnALayoutWithEveryKeyOfItsCodes() {
        val bare = own("qwerty").replace(Regex("<key id=\"star\"[^>]*/>"), "")
        fun lacks(text: String) = TableKeys.TABLES.keys.associateWith { ImKeyboards.tableLacks(it, read(text).choice) }.filterValues { it.isNotEmpty() }
        assertEquals(mapOf(InputMethodCatalog.CANGJIE to "*", InputMethodCatalog.ERBI to "*"), lacks(bare))
        assertEquals(emptyMap<String, String>(), lacks(own("qwerty")))
        val noZ = own("qwerty").replace("send=\"z\"", "send=\"commit:z\"")
        assertEquals(setOf(InputMethodCatalog.CANGJIE, InputMethodCatalog.ZIRANMA, InputMethodCatalog.ERBI), lacks(noZ).keys)
        val noC = own("qwerty").replace("send=\"c\"", "send=\"commit:c\"")
        assertEquals(TableKeys.TABLES.mapValues { "c" }, lacks(noC))
        // a key whose tap is 按键 * types it, what the file writes for a swipe does not
        fun with(key: String) = bare.replaceFirst("<key id=\"semicolon\"", "$key<key id=\"semicolon\"")
        assertEquals(emptyMap<String, String>(), lacks(with("<key id=\"s1\" label=\"*\" send=\"shortcut:press_u002a\"/>")))
        assertEquals("*", lacks(with("<key id=\"s1\" label=\"1\" send=\"1\" shortcut=\"mine/s1\" swipe-down=\"shortcut:press_u002a\"/>"))[InputMethodCatalog.CANGJIE])
    }

    @Test
    fun oneThatFailsWhatItIsHeldToIsNotDrawnItsBaseKnown() {
        // a direction override typed: refused as it is read, though it was let in (an older build's, a restore's)
        val r = read(own("k18").replaceFirst("<row", "<row><key id=\"rlo\" label=\"x\" send=\"commit:&#x202E;\" shortcut=\"my-k18/rlo\"/></row>\n  <row"))
        assertFalse(r.choice.drawn)
        assertEquals(listOf("hidden-chars"), r.problems.map { it.key })
        assertEquals(ImKeyboard.KEYS18, ImKeyboards.baseOf(r.choice))
        assertEquals(ImKeyboard.KEYS18, ImKeyboards.effective(InputMethodCatalog.PINYIN, ImKeyboard.CUSTOM, ShuangpinScheme.ZIRANMA, r.choice))
    }

    @Test
    fun aNumberBoardIsForThePadsItNamesAndDrawnThere() {
        // 123's alone where it names none; the pads it names, each held to its keys
        val full = read(own("number")).choice
        assertTrue(full.drawn)
        assertEquals("number", full.family)
        assertEquals(listOf("full"), full.pads)
        // 0.7.0's phone pad named: the full one, whose fields it had
        val two = read(own("number").replaceFirst("based-on=\"number\"", "based-on=\"number\" pads=\"full phone\"")).choice
        assertEquals(listOf("full"), two.pads)
        assertTrue(two.drawn)
        // the symbols' none
        val symbols = read(own("symbols")).choice
        assertEquals("symbols", symbols.family)
        assertEquals(emptyList<String>(), symbols.pads)
        assertTrue(symbols.drawn)
    }
}
