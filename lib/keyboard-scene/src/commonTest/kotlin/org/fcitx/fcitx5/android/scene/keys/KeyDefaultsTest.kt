/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.keys

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class KeyDefaultsTest {
    private fun texts(l: DefaultList?) = l?.items?.map { it.text }

    @Test
    fun aGroupsCornerIsFirstAndItsSymbolsTheLettersOwn() {
        val qw = KeyDefaults.grouped("qw", "1")
        assertEquals(listOf("Q", "W", "1", "q", "w"), texts(qw))
        assertEquals(Item("1", Commit.Keypad('1')), qw.first)
        assertEquals(2, qw.focus)
        assertEquals(listOf("A", "S", "6", "a", "s", "@", "*"), texts(KeyDefaults.grouped("as", "6")))
        val zx = KeyDefaults.grouped("zx", "~")
        assertEquals(Item("~"), zx.first)
        assertEquals(listOf("Z", "X", "~", "z", "x"), zx.row.map { it.text })
    }

    @Test
    fun aSemicolonsCapitalIsAColon() {
        assertEquals(listOf("L", ":", "l", ";"), KeyDefaults.grouped("l;", null).row.map { it.text })
    }

    @Test
    fun aCornerIsWhatItTypes() {
        fun first(written: String) = KeyDefaults.grouped("zx", written).first
        assertEquals(Item("qq", Commit.AsIs), first("commit:qq"))
        assertEquals(Item("!"), first("key:!"))
        assertEquals(Item("5", Commit.Keypad('5')), first("keypad:5"))
        assertEquals(Item("\uD83D\uDE00"), first("code:U+1F600"))
        assertEquals(Item("、"), first("code:U+3001"))
        assertEquals(Item("", Commit.Action("code:U+D800")), first("code:U+D800"), "half a surrogate pair is no character")
        for (action in listOf("sym:BackSpace", "ime-picker", "lang", "caps")) assertEquals(Item("", Commit.Action(action)), first(action))
    }

    @Test
    fun aPresetIsItsKeysOrItsCapitals() {
        assertEquals(listOf("1", "Q"), texts(KeyDefaults.preset("q")))
        assertEquals(listOf("1", "q"), texts(KeyDefaults.preset("q", caps = true)))
        assertNull(KeyDefaults.preset("ㄅ"))
    }

    @Test
    fun commaAndPeriodAreTheSameOnEveryKeyboard() {
        val comma = KeyDefaults.function("comma")!!
        assertEquals(listOf(".", "?", "!", ":", ";", "\"", "'", "(", ")", "~"), texts(comma))
        assertEquals(Item("."), comma.first)
        assertEquals(",", KeyDefaults.function("period")?.first?.text)
        assertNull(KeyDefaults.function("space"))
    }

    @Test
    fun thePresetTableReadsMarksAsWritten() {
        assertEquals(listOf("¢", "€", "£", "¥", "₹", "₽", "₺", "₩", "₱", "₿"), PresetLists.of("$"))
        assertEquals(listOf("1", "Q"), PresetLists.of("q"))
        assertNull(PresetLists.of("ㄅ"))
    }
}
