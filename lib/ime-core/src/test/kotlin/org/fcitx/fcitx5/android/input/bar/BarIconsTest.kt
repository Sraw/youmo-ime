/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.scene.SceneIconNames
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Every icon of the bar and the panels has a theme's name, one name to one thing done. */
class BarIconsTest {

    private val all = (BarIcons.BAR + BarIcons.PANELS).distinct()

    // a button added to the toolbar without a name is red here (the `when` of BarIcons.of makes it a compile error too)
    @Uat("ST-128")
    @Test
    fun everyToolbarButtonAndTheMenuKeyHaveANameAThemeMayWrite() {
        for (b in ToolbarButton.entries) assertTrue("$b: ${BarIcons.of(b).name}", BarIcons.of(b).name in SceneIconNames.ALL)
        for (open in listOf(true, false)) assertTrue(BarIcons.menu(open).name in SceneIconNames.ALL)
        assertEquals(listOf("toolbar-collapse", "toolbar-expand"), listOf(BarIcons.menu(true).name, BarIcons.menu(false).name))
        assertEquals(listOf("trad-simp", "trad-simp-off"), listOf(BarIcons.of(ToolbarButton.TradSimp, true).name, BarIcons.of(ToolbarButton.TradSimp, false).name))
        for (i in all) assertTrue(i.name, i.name in SceneIconNames.ALL)
        assertTrue(BarIcons.BAR.containsAll(ToolbarButton.entries.map(BarIcons::of)))
        // both states read ahead, the bar's button and its cell in ⋯'s panel drawing the same
        assertTrue(BarIcons.BAR.containsAll(ToolbarButton.entries.flatMap { listOf(BarIcons.of(it, true), BarIcons.of(it, false)) }))
        // the buttons beside the keys too: read ahead with the bar
        assertTrue(BarIcons.BAR.containsAll(listOf(BarIcons.ONE_HANDED_EXIT, BarIcons.TOUCH_KEYBOARD, BarIcons.CANDIDATES_PREV, BarIcons.CANDIDATES_NEXT)))
        assertEquals(listOf("one-handed-exit", "touch-keyboard", "candidates-prev", "candidates-next"),
            listOf(BarIcons.ONE_HANDED_EXIT, BarIcons.TOUCH_KEYBOARD, BarIcons.CANDIDATES_PREV, BarIcons.CANDIDATES_NEXT).map { it.name })
    }

    // the engine's toggle on the bar and in the panel is one picture a state
    @Test
    fun aButtonsStatesAreTheEnginesIconsOfThem() {
        assertEquals(BarIcons.engine("fcitx-chttrans-active"), BarIcons.of(ToolbarButton.TradSimp, true))
        assertEquals(BarIcons.engine("fcitx-chttrans-inactive"), BarIcons.of(ToolbarButton.TradSimp, false))
        assertEquals(BarIcons.engine("fcitx-fullwidth-active"), BarIcons.of(ToolbarButton.FullWidth, true))
        assertEquals(BarIcons.engine("fcitx-fullwidth-inactive"), BarIcons.of(ToolbarButton.FullWidth, false))
        assertEquals(BarIcons.engine("fcitx-punc-active"), BarIcons.of(ToolbarButton.Punctuation, true))
        assertEquals(BarIcons.engine("fcitx-punc-inactive"), BarIcons.of(ToolbarButton.Punctuation, false))
        assertEquals(BarIcons.of(ToolbarButton.Undo), BarIcons.of(ToolbarButton.Undo, true))
    }

    // not the preference's key made into a name: the stored values are never renamed, the names are a theme's
    @Test
    fun theNamesAreWrittenNotMadeOfTheStoredKeys() {
        assertEquals("cursor-move", BarIcons.of(ToolbarButton.CursorMove).name)
        assertEquals("cursor_move", ToolbarButton.CursorMove.key)
        assertEquals("hide-keyboard", BarIcons.of(ToolbarButton.Hide).name)
        assertEquals("choose-keyboard", BarIcons.of(ToolbarButton.Keyboard).name)
        assertEquals("quick-input", BarIcons.of(ToolbarButton.QuickPhrase).name)
        assertEquals("habits-off", BarIcons.of(ToolbarButton.Habits).name)
    }

    // the bar shares a command's name only where it does that command's job; no name stands for two images
    @Uat("ST-129")
    @Test
    fun aNameIsOneThingDone() {
        val shared = all.map { it.name }.filter { it in SceneIconNames.COMMANDS }.toSet()
        assertEquals(
            setOf("undo", "redo", "cursor-move", "clipboard", "quick-input", "emoji", "voice", "hide-keyboard", "choose-keyboard", "trad-simp",
                "full-width", "punctuation", "handwriting", "floating", "language", "more", "cursor-left", "cursor-right", "one-handed", "voice-board", "key-sound", "vibration"),
            shared,
        )
        for ((name, icons) in all.groupBy { it.name }) assertEquals(name, 1, icons.map { it.fallback }.distinct().size)
        // the bar's own are no key's nor command's
        assertTrue(SceneIconNames.TOOLBAR.none { it in SceneIconNames.COMMANDS || it in SceneIconNames.KEYS })
        assertTrue(SceneIconNames.PANEL.none { it in SceneIconNames.COMMANDS || it in SceneIconNames.KEYS })
        assertEquals((SceneIconNames.TOOLBAR + SceneIconNames.PANEL).toSet(), all.map { it.name }.toSet() - SceneIconNames.COMMANDS.toSet() - SceneIconNames.KEYS.toSet())
    }
}
