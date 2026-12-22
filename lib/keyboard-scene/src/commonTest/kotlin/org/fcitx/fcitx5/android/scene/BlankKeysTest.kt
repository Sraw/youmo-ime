/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.Fixtures.ok
import org.fcitx.fcitx5.android.scene.Fixtures.theme
import org.fcitx.fcitx5.android.scene.layout.LayoutReader
import org.fcitx.fcitx5.android.scene.theme.BlankKeys
import org.fcitx.fcitx5.android.scene.theme.Theme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

// the one rule the app's import and the theme maker refuse a pack by: Shift, Backspace, Space, Return never blank
class BlankKeysTest {
    private val qwerty = BlankKeys.Board(Fixtures.qwerty)

    // the same keys under another board's id: what a theme's @keyboard= tells apart
    private val other = BlankKeys.Board(LayoutReader.layout(Fixtures.qwertySource.replaceFirst("id=\"qwerty\"", "id=\"other\"")).ok())

    private fun found(t: Theme) = BlankKeys.find(t, listOf(qwerty, other), limit = 100)

    @Test
    fun aThemeThatHidesNothingLeavesNothingBlank() {
        assertEquals(emptyList<BlankKeys.Blank>(), found(Fixtures.materialLight))
    }

    @Test
    fun aKeyHiddenWithNoImageIsFoundOnEveryBoard() {
        val blanks = found(theme("""<style select="*/enter" hidden="true"/>"""))
        assertEquals(setOf("qwerty/enter", "other/enter"), blanks.map { "${it.board}/${it.key}" }.toSet())
    }

    // two boards of one <keyboard id> (emoji.xml's and emoticon.xml's are both `emoji`): each asked, each its own keys,
    // each told by the id it is drawn as
    @Test
    fun twoBoardsOfOneKeyboardIdAreEachAsked() {
        val twin = BlankKeys.Board(LayoutReader.layout(Fixtures.qwertySource.replace(Regex("<key id=\"backspace\"[^>]*/>"), "")).ok(), id = "twin")
        check(twin.layout.id == "qwerty")
        fun found(t: Theme) = BlankKeys.find(t, listOf(qwerty, twin), limit = 100).map { "${it.board}/${it.key}" }.toSet()
        assertEquals(setOf("qwerty/enter", "twin/enter"), found(theme("""<style select="*/enter" hidden="true"/>""")))
        // the twin has no ⌫: its keys are its own, not those of the board asked before it of the same id
        assertEquals(setOf("qwerty/backspace"), found(theme("""<style select="*/backspace" hidden="true"/>""")))
    }

    @Test
    fun aBoardsOwnSceneIsAskedOnThatBoardAloneAndAlwaysThere() {
        // hidden on qwerty alone, its image qwerty's: the app draws qwerty with @keyboard=qwerty on, never the other
        // board with it, so nothing is blank (the other board's Return was once tried under qwerty's scene)
        assertEquals(
            emptyList<BlankKeys.Blank>(),
            found(theme("""<style select="@keyboard=qwerty */enter" hidden="true"/>""", """<style select="qwerty/enter" fill="image(e.png, 1 1 1 1)"/>""")),
        )
        // the board's scene is on in every scene there: hidden on qwerty with no image is found, on qwerty only
        val blanks = found(theme("""<style select="@keyboard=qwerty */enter" hidden="true"/>"""))
        assertEquals(setOf("qwerty/enter"), blanks.map { "${it.board}/${it.key}" }.toSet())
    }

    @Test
    fun aStateTheStylesNameIsTried() {
        val blanks = found(theme("""<style select="*/shift:locked" hidden="true"/>"""))
        assertTrue(blanks.isNotEmpty() && blanks.all { it.key == "shift" && KeyState.Locked in it.states }, "$blanks")
    }

    @Test
    fun tooManyScenesTogetherAreRefusedNotHalfAsked() {
        // 20 input methods, 4 fields, 20 boards: 1600 sets of one of each, past what is tried
        val styles = (1..20).map { """<style select="@im=m$it */enter" hidden="true"/>""" } +
            listOf("password", "url", "number", "email").map { """<style select="@field=$it */enter" hidden="true"/>""" } +
            (1..20).map { """<style select="@keyboard=b$it */enter" hidden="true"/>""" }
        assertEquals(listOf(BlankKeys.TOO_MANY), found(theme(*styles.toTypedArray())))
    }

    // each list within its own limit, together a quarter of an hour
    @Test
    fun manySelectorsInManyScenesAndStatesAreRefusedBeforeTheyAreAsked() {
        fun of(classes: Int): Theme {
            val scenes = listOf("pinyin", "english", "stroke").flatMap { im -> listOf("flat", "dark", "split", "floating").map { "@im=$im @$it key" } }
            val states = listOf("on", "selected", "locked", "shifted", "disabled").map { "key:$it" }
            return theme("""<style select="${(scenes + states + (0 until classes).map { "key.c$it" }).joinToString(",")}" fill="#ffffff"/>""")
        }
        assertEquals(emptyList<BlankKeys.Blank>(), found(of(0)))
        assertEquals(listOf(BlankKeys.TOO_MANY), found(of(5000)))
    }

    private fun white(selectors: List<String>) = theme("""<style select="${selectors.joinToString(",")}" fill="#ffffff"/>""")

    // more than a real theme by far, checked in a moment: the first by its keys, the second in scenes of one board each
    @Test
    fun manyKeysOrBoardsStyledSinglyAreChecked() {
        val forms = listOf("compact", "landscape", "floating", "split", "one-handed", "dark", "flat")
        val keys = listOf("key:locked", "key:shifted") + listOf("pinyin", "english", "stroke", "wubi").flatMap { im ->
            forms.flatMap { form -> ('a'..'z').map { "@im=$im @$form */$it" } }
        }
        val onBoards = ('a'..'z').flatMap { k -> (0 until 8).map { "b$it/$k" } } +
            listOf("pinyin", "english", "stroke", "wubi", "cangjie").flatMap { im ->
                listOf("qwerty", "other", "b2", "b3", "b4", "b5").flatMap { board ->
                    listOf("dark", "landscape").flatMap { form -> listOf("locked", "shifted", "on").map { "@im=$im @keyboard=$board @$form key:$it" } }
                }
            }
        for (all in listOf(keys, onBoards)) assertEquals(emptyList<BlankKeys.Blank>(), found(white(all)), "${all.size}")
    }

    // a file of 9 KB that takes seconds: six input methods, five forms and four fields together, in five states
    @Test
    fun aSmallThemeOfEverySceneTogetherIsRefused() {
        val all = listOf("on", "selected", "locked", "shifted", "disabled").map { "key:$it" } +
            listOf("pinyin", "shuangpin", "english", "table", "wubi", "stroke").flatMap { im ->
                listOf("flat", "floating", "split", "one-handed", "dark").flatMap { form ->
                    listOf("password", "url", "number", "email").map { "@im=$im @$form @field=$it key" }
                }
            }
        assertEquals(listOf(BlankKeys.TOO_MANY), found(white(all)))
    }
}
