/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.input.editing.NumberKind
import org.fcitx.fcitx5.android.input.keyboard.LayoutSwitchPolicy.Target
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
    fun aNumberFieldsPadIsTheNumberKeyboard() {
        val pad = FieldPad()
        // a text field: as the switching says
        assertEquals(Target.Keyboard("Number"), pad.shown(Target.Keyboard("Number"), "Text"))
        assertEquals(Target.Unchanged, pad.shown(Target.Unchanged, "Text"))
        assertEquals(Target.SymbolPicker, pad.shown(Target.SymbolPicker, "Text"))
        pad.field = NumberPad.of(NumberKind.PHONE)
        // the 123 key after ABC in a phone field: the number keyboard, as anywhere
        assertEquals(Target.Keyboard("Number"), pad.shown(Target.Keyboard("Number"), "Text"))
        assertEquals(Target.Unchanged, pad.shown(Target.Unchanged, "Number"))
        assertEquals(Target.Keyboard("Text"), pad.shown(Target.Keyboard("Text"), "Number"))
        assertEquals("Number", pad.known("Number"))
        assertEquals("T9", pad.known("T9"))
    }

    @Test
    fun theUsersNumberBoardIsShownWhereChosen() {
        val mine = CustomChoice("my-num", "大数字", "number", "number", stamp = "1-2", pads = listOf("full"))
        val pad = FieldPad().apply { numbers = mine }
        val full = "Number|my-num@1-2"
        // the 123 key in a text field: the user's
        assertEquals(Target.Keyboard(full), pad.shown(Target.Keyboard("Number"), "Text"))
        // shown already: as it is; the switching knows it as the number keyboard
        assertEquals(Target.Unchanged, pad.shown(Target.Unchanged, full))
        assertEquals("Number", pad.known(full))
        // a phone's or a date's field: the user's too
        pad.field = NumberPad.of(NumberKind.PHONE)
        assertEquals(Target.Unchanged, pad.shown(Target.Unchanged, full))
        pad.field = NumberPad.of(NumberKind.DATETIME)
        assertEquals(Target.Keyboard(full), pad.shown(Target.Keyboard("Number"), "Text"))
        // the file replaced (another stamp): shown anew; the app's again where none is chosen
        pad.field = null
        pad.numbers = mine.copy(stamp = "3-4")
        assertEquals(Target.Keyboard("Number|my-num@3-4"), pad.shown(Target.Unchanged, full))
        pad.numbers = null
        assertEquals(Target.Keyboard("Number"), pad.shown(Target.Unchanged, full))
        // the letters, whatever draws them, left to the switching
        assertEquals(Target.Unchanged, pad.shown(Target.Unchanged, "Text|my-qwerty@1-2"))
    }
}
