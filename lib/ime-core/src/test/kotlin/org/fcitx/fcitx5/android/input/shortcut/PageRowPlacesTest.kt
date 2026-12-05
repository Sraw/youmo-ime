/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.shortcut

import org.fcitx.fcitx5.android.input.shortcut.PageRowPlaces.Slot
import org.junit.Assert.assertEquals
import org.junit.Test

class PageRowPlacesTest {

    private fun key(name: String) = KeyShortcutPages.Key(name, "t/$name")

    private val page = KeyShortcutPages.Page("t", listOf(listOf(key("q"), key("w")), listOf(key("e"))))
    private val places = mapOf("t/q" to 0.0..10.0, "t/w" to 10.0..20.0, "t/e" to 25.0..40.0)

    private fun rows(p: Map<String, ClosedFloatingPointRange<Double>>) = PageRowPlaces.of(page, p).rows

    // a row with a key not on the board (one the layout hides), or out of order, is centred; the other rows stay placed
    @Test
    fun aRowThatCantBePlacedIsCentredAlone() {
        assertEquals(listOf(listOf(0f..0.25f, 0.25f..0.5f), listOf(0.625f..1f)), rows(places))
        assertEquals(listOf(listOf(0f..0.5f, 0.5f..1f), null), rows(places - "t/e"))
        assertEquals(listOf(null, listOf(0.625f..1f)), rows(places + ("t/w" to 0.0..10.0) + ("t/q" to 10.0..20.0)))
        assertEquals(listOf(null, null), rows(emptyMap()))
    }

    @Test
    fun theSpanIsThePagesKeysWidthOnTheBoard() {
        assertEquals(40.0, PageRowPlaces.of(page, places).span, 0.0)
        // a board key the page lacks widens nothing
        assertEquals(40.0, PageRowPlaces.of(page, places + ("t/z" to 40.0..90.0)).span, 0.0)
        assertEquals(0.0, PageRowPlaces.of(page, mapOf("t/q" to 5.0..5.0)).span, 0.0)
    }

    // a function key's bare name is found under the board's `fn/` one
    @Test
    fun aBareNameIsFoundAsAFunctionKey() {
        val named = KeyShortcutPages.Page("t", listOf(listOf(KeyShortcutPages.Key("空格", "space"), key("q"))))
        assertEquals(listOf(listOf(0f..0.5f, 0.5f..1f)), PageRowPlaces.of(named, mapOf("fn/space" to 0.0..5.0, "t/q" to 5.0..10.0)).rows)
    }

    // keys a hair apart are side by side, not out of order
    @Test
    fun keysWithinTheSlackStillTouch() {
        val touching = places + ("t/w" to 9.999..20.0)
        assertEquals(2, rows(touching)[0]!!.size)
    }

    @Test
    fun aRowsSlotsAddUpToTheBoardWithGapsWhereItLacksAColumn() {
        assertEquals(listOf(Slot(0, 0.25f), Slot(1, 0.25f), Slot(null, 0.5f)), PageRowPlaces.slots(listOf(0f..0.25f, 0.25f..0.5f)))
        assertEquals(listOf(Slot(null, 0.625f), Slot(0, 0.375f)), PageRowPlaces.slots(listOf(0.625f..1f)))
        // 笔画's fifth column missing: a gap between, none at the ends
        assertEquals(
            listOf(Slot(0, 0.2f), Slot(null, 0.2f), Slot(1, 0.6f)),
            PageRowPlaces.slots(listOf(0f..0.2f, 0.4f..1f)),
        )
        // a hair short of the edge: no sliver of a gap after it
        assertEquals(listOf(Slot(0, 0.99995f)), PageRowPlaces.slots(listOf(0f..0.99995f)))
    }
}
