/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.input.voice.VoiceCommit
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class FieldRestartTest {
    private val shared = PasswordField.Start(VoiceCommit.Field("org.example.chat", -1, 0x1), 6, 0)
    private val own = shared.copy(field = shared.field.copy(fieldId = 0x7f0a0012))

    private fun same(was: PasswordField.Start?, now: PasswordField.Start, cursor: Int, identical: Boolean = false, other: Boolean = false) =
        FieldRestart.same(was, now, cursor, identical) { other }

    @Test
    fun aViewOfItsOwnIsTheSameWhereverItsCursorIs() {
        assertTrue(same(own, own.copy(cursor = 3), 3))
        assertTrue("emptied by its app", same(own, own, 3))
        assertTrue("the screen turned: its start's cursor", same(shared, shared, 3, identical = true))
        assertFalse("another view", same(own, own.copy(field = own.field.copy(fieldId = 0x7f0a0013)), 3))
        assertFalse("another action", same(own, own.copy(imeOptions = 5), 3))
        assertFalse("nothing before", same(null, own, 0))
    }

    @Test
    fun ofAViewOfManyOnlyTheSameTextGoesOn() {
        assertTrue(same(shared, shared.copy(cursor = 3), 3))
        assertFalse("as long, but another", same(shared, shared.copy(cursor = 3), 3, other = true))
        assertTrue("its app wrote in a view of its own", same(own, own.copy(cursor = 3), 3, other = true))
        assertFalse("elsewhere", same(shared, shared.copy(cursor = 2), 3))
        assertFalse("both empty", same(shared, shared, 0))
        val hinted = shared.copy(field = shared.field.copy(hintText = "city"), cursor = 3)
        assertFalse("another hint", same(shared, hinted, 3))
        for (variation in listOf(0xa0, 0xd0, 0xe0)) {
            val web = own.copy(field = own.field.copy(inputType = 0x1 or variation))
            assertFalse("a WebView with an id", same(web, web, 3))
        }
    }
}
