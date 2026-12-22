/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.shortcut

import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class KeyShortcutsTest {

    private val paste = KeyShortcut.Command(KeyCommand.Paste)

    // contract: the keys' names in the stored lines
    @Test
    fun aKeyIsNamedByItsPageAndItself() {
        assertEquals("full", KeyShortcuts.formOf("full/a"))
        assertEquals("fn/space.up", KeyShortcuts.functionKey("space", up = true))
        assertEquals("fn/space.down", KeyShortcuts.functionKey("space", up = false))
        assertEquals("g14/cv", KeyShortcuts.charKey("g14", "cv"))
    }

    @Test
    fun aStoredCommandKeyNamesItsCommand() {
        KeyCommand.entries.forEach { assertEquals(it, KeyCommand.ofKey(it.key)) }
        assertNull(KeyCommand.ofKey("nothing"))
        assertEquals(setOf(KeyCommand.Copy, KeyCommand.Cut), KeyCommand.entries.filter { it.readsField }.toSet())
    }

    // each stroke's command is the engine's stroke of its name, in the strokes' order, and only those are strokes
    @Test
    fun theStrokesAreTheEnginesFive() {
        val strokes = KeyCommand.entries.filter { it.stroke != null }
        assertEquals(StrokeKeys.STROKES, strokes.map { it.stroke }.joinToString(""))
        val filters = listOf(KeyCommand.FilterKind, KeyCommand.Singles, KeyCommand.Tone1, KeyCommand.Tone2, KeyCommand.Tone3, KeyCommand.Tone4)
        assertEquals(strokes + filters, KeyCommand.entries.filter { it.group == KeyCommand.Group.Stroke })
        assertEquals(listOf(1, 2, 3, 4), filters.mapNotNull { it.tone })
        assertEquals(listOf("stroke_h", "stroke_s", "stroke_p", "stroke_n", "stroke_z"), strokes.map { it.key })
        assertTrue(strokes.none { it.readsField })
    }
}
