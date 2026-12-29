/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.layout

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.rs.LayoutDrawn
import org.fcitx.fcitx5.android.engine.rs.SceneFiles
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

// a user layout read to be drawn: what the keyboard options make of it
class CustomLayoutChoicesTest {

    private val boards = File(System.getProperty("scene.src"), "commonMain/layouts").listFiles()!!.associate { it.nameWithoutExtension to it.readText() }

    private fun own(id: String) = boards.getValue(id).replaceFirst("id=\"$id\"", "id=\"my-$id\" based-on=\"$id\"")

    private fun drawn(text: String) =
        SceneFiles.layoutDrawn(Regex(" id=\"([^\"]*)\"").find(text)!!.groupValues[1], text, SceneFiles.From.OWN, "0.6.1").orNull()!!

    private fun read(text: String) = CustomLayoutChoices.of(drawn(text), "1-2")!!

    @Test
    fun theAppsBoardsMadeOnesOwnAreDrawnAsWhatTheyAre() {
        val qwerty = read(own("qwerty"))
        assertTrue(qwerty.drawn)
        assertEquals("letters", qwerty.family)
        assertEquals("qwerty", qwerty.basedOn)
        assertEquals("1-2", qwerty.stamp)
        val k18 = read(own("k18"))
        assertEquals(NineKeyLetters.G18.tag().split(','), k18.groups)
        assertEquals(ImKeyboard.NINE_KEYS, ImKeyboards.baseOf(read(own("nine"))))
    }

    @Test
    @Uat("KB-495")
    fun aTableIsTypedOnALayoutWithEveryKeyOfItsCodes() {
        val bare = own("qwerty").replace(Regex("<key id=\"semicolon\"[^>]*/>"), "")
        fun lacks(text: String) = (drawn(text) as LayoutDrawn.Done).tables.filterValues { it.isNotEmpty() }
        assertEquals(mapOf(InputMethodCatalog.ERBI to ";"), lacks(bare))
        assertEquals(emptyMap<String, String>(), lacks(own("qwerty")))
        val noZ = own("qwerty").replace("send=\"z\"", "send=\"commit:z\"")
        assertEquals(setOf(InputMethodCatalog.CANGJIE, InputMethodCatalog.ZIRANMA, InputMethodCatalog.ERBI), lacks(noZ).keys)
        val noC = own("qwerty").replace("send=\"c\"", "send=\"commit:c\"")
        assertEquals(listOf(InputMethodCatalog.WUBI, InputMethodCatalog.CANGJIE, InputMethodCatalog.ZIRANMA, InputMethodCatalog.ERBI, InputMethodCatalog.WUBI_PINYIN).associateWith { "c" }, lacks(noC))
        // a key whose tap is 按键 ; types it, what the file writes for a swipe does not
        fun with(key: String) = bare.replaceFirst("<key id=\"star\"", "$key<key id=\"star\"")
        assertEquals(emptyMap<String, String>(), lacks(with("<key id=\"s1\" label=\";\" send=\"shortcut:press_u003b\"/>")))
        assertEquals(";", lacks(with("<key id=\"s1\" label=\"1\" send=\"1\" shortcut=\"mine/s1\" swipe-down=\"shortcut:press_u003b\"/>"))[InputMethodCatalog.ERBI])
    }

    @Test
    fun oneThatFailsWhatItIsHeldToIsNotDrawnItsBaseKnown() {
        // a direction override typed: refused as it is read, though it was let in (an older build's, a restore's)
        val r = drawn(own("k18").replaceFirst("<row", "<row><key id=\"rlo\" label=\"x\" send=\"commit:&#x202E;\" shortcut=\"my-k18/rlo\"/></row>\n  <row"))
        assertEquals(listOf("hidden-chars"), (r as LayoutDrawn.Not).findings.map { it.key })
        val choice = CustomLayoutChoices.of(r, "1-2")!!
        assertFalse(choice.drawn)
        assertEquals(ImKeyboard.KEYS18, ImKeyboards.baseOf(choice))
    }

    @Test
    fun aNumberBoardIsForThePadsItNamesAndDrawnThere() {
        // 123's alone where it names none; the pads it names, each held to its keys
        val full = read(own("number"))
        assertTrue(full.drawn)
        assertEquals("number", full.family)
        assertEquals(listOf("full"), full.pads)
        // 0.7.0's phone pad named: the full one, whose fields it had
        val two = read(own("number").replaceFirst("based-on=\"number\"", "based-on=\"number\" pads=\"full phone\""))
        assertEquals(listOf("full"), two.pads)
        assertTrue(two.drawn)
        // the symbols' none
        val symbols = read(own("symbols"))
        assertEquals("symbols", symbols.family)
        assertEquals(emptyList<String>(), symbols.pads)
        assertTrue(symbols.drawn)
    }
}
