/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.input.voice.VoiceCommit
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PasswordFieldTest {
    private val page = PasswordField.Start(VoiceCommit.Field("org.example.zip", -1, 0x81), 6, 0)

    @Test
    fun restartedWhereItWasItGoesOn() {
        assertTrue(PasswordField.goesOn(page, page.copy(cursor = 2), 2, identical = false))
        assertTrue("nothing typed yet", PasswordField.goesOn(page, page, 0, identical = false))
        assertTrue("the screen turned: its start's cursor", PasswordField.goesOn(page, page, 2, identical = true))
    }

    @Test
    fun anotherOfTheSameViewIsAnother() {
        assertFalse("nothing before", PasswordField.goesOn(null, page, 0, identical = false))
        assertFalse("empty after one typed in", PasswordField.goesOn(page, page, 2, identical = false))
        assertFalse("another action", PasswordField.goesOn(page, page.copy(imeOptions = 5), 0, identical = false))
        val confirm = page.copy(field = page.field.copy(fieldName = "confirm"), cursor = 2)
        assertFalse(PasswordField.goesOn(page, confirm, 2, identical = false))
    }

    @Test
    fun emptiedByItsAppAFieldOfItsOwnGoesOn() {
        fun emptied(fieldId: Int, inputType: Int = 0x81) =
            page.copy(field = page.field.copy(fieldId = fieldId, inputType = inputType)).let { PasswordField.goesOn(it, it, 2, identical = false) }
        assertTrue("a layout's id", emptied(0x7f0a0012))
        assertTrue("the system's", emptied(0x01020003))
        assertFalse("none: Compose", emptied(-1))
        assertFalse(emptied(0))
        assertFalse("made at run time: Flutter's one view", emptied(0x2a))
        assertFalse("a WebView with an id", emptied(0x7f0a0012, inputType = 0xe1))
        val own = page.copy(field = page.field.copy(fieldId = 0x7f0a0012))
        assertFalse("another action", PasswordField.goesOn(own, own.copy(imeOptions = 5), 2, identical = false))
    }
}
