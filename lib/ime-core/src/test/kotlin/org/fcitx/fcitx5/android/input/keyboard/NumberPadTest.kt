/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.assertParity
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.input.editing.NumberKind
import org.fcitx.fcitx5.android.scene.keys.ScrollDefaults
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class NumberPadTest {

    private fun list(pad: NumberPad?) = ScrollDefaults.of(pad!!.list)!!.map { (it as ScrollItem.Text).text }.toSet()

    @Test
    fun everyNumberFieldGetsTheOnePad() = assertRows(
        "a text field: the letters" to { assertNull(NumberPad.of(null)) },
        // an amount declared decimal takes a minus: what a field declares is no list of what it takes
        "any number field, decimal, signed or a PIN: the whole pad, a point and a minus at hand" to {
            assertEquals(NumberPad.FULL, NumberPad.of(NumberKind.NUMBER))
            assertEquals(ScrollDefaults.NUMBER, NumberPad.FULL.list)
            assertEquals(setOf("+", "-", "*", "/", "%", ",", ":", "(", ")", "#"), list(NumberPad.FULL))
        },
        // the list has a dialler's + * # - ( ) , and a date's - / : already
        "a phone field: the same pad" to { assertEquals(NumberPad.FULL, NumberPad.of(NumberKind.PHONE)) },
        "a date, a time: the same pad" to { assertEquals(NumberPad.FULL, NumberPad.of(NumberKind.DATETIME)) },
    )

    @Test
    fun theOnePadIsTheNumberKeyboardsLayoutAndAListOfItsOwn() {
        assertEquals(listOf(NumberPad.FULL), NumberPad.entries)
        assertEquals("Number", NumberPad.FULL.layout)
        assertEquals(setOf("Number"), NumberPad.layouts)
        assertTrue(NumberPad.FULL.list in ScrollDefaults.IDS)
        assertEquals("full", NumberPad.FULL.id)
        assertEquals(NumberPad.FULL, NumberPad.shownBy("Number|my-num@1-2"))
        assertNull(NumberPad.shownBy("Text|my-num@1-2"))
        // 0.7.0's phone and date pads are no keyboards now
        assertNull(NumberPad.shownBy("Number.PHONE"))
    }

    @Test
    fun aFieldsPadIsTheRustCratesToo() = assertParity("keys/key-policies") { f ->
        if (f[0] != "pad") return@assertParity null
        val pad = NumberPad.of(NumberKind.entries.firstOrNull { it.name == f[1] })
        listOf(pad?.let { "${it.id} ${it.list} ${it.layout}" }, NumberPad.layouts)
    }
}
