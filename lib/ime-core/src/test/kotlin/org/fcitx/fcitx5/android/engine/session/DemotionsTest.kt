/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test

/** [Demotions.place]: the first page's demoted words go to the page's end, nothing handed out moves. */
class DemotionsTest {
    private val list = "abcdefghij".map { it.toString() }

    private fun place(demoted: String, frozen: Int = 0, page: Int = 7, anchored: String = "", of: List<String> = list) =
        Demotions.place(of, frozen, page, { it in demoted }, { it in anchored }).joinToString("")

    @Test
    fun theFirstPagesDemotedGoPastItInTheirOrder() {
        assertEquals("bcdefghaij", place("a"))
        assertEquals("acdfghibej", place("eb"))
    }

    @Test
    fun oneAlreadyPastTheFirstPageStays() {
        assertEquals("abcdefghij", place("i"))
        assertEquals("bcdefghaij", place("ai"))
    }

    @Test
    fun whatWasHandedOutStays() {
        assertEquals("abcdefghij", place("a", frozen = 7))
        // the rest of the page: past it, never before what is handed out
        assertEquals("abcefghdij", place("ad", frozen = 3))
        assertEquals("abcdeghfij", place("f", frozen = 5))
        assertEquals("abcdefghij", place("h", frozen = 9))
    }

    @Test
    fun aPhraseAtItsOrderKeepsItsPlace() {
        // c at its order 3: the others go round it
        assertEquals("bdcefghaij", place("a", anchored = "c"))
        // h at its order 8, where a would go: a after it
        assertEquals("bcdefgihaj", place("a", anchored = "h"))
        // a phrase demoted stays where its order put it
        assertEquals("abcdefghij", place("c", anchored = "c"))
    }

    @Test
    fun aShortListPutsThemLast() {
        assertEquals("bcda", place("a", of = list.take(4)))
        assertEquals("bdac", place("ac", of = list.take(4)))
    }

    @Test
    fun nothingDemotedIsTheListItself() {
        assertSame(list, Demotions.place(list, 0, 7, { false }))
        assertSame(list, Demotions.place(list, 7, 7, { true }))
    }
}
