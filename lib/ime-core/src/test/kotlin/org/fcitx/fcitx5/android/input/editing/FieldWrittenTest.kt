/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.editing

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

class FieldWrittenTest {
    @Test
    fun theFieldsOfOneViewAreToldApartByWhatTheySayOfThemselves() {
        val chat = FieldWritten.field("app", 1, type = 1, name = null, hint = "Message")
        assertEquals(chat, FieldWritten.field("app", 1, type = 1, name = null, hint = "Message"))
        assertNotEquals(chat, FieldWritten.field("app", 1, type = 1, name = null, hint = "Search"))
        assertNotEquals(chat, FieldWritten.field("app", 1, type = 1, name = "q", hint = "Message"))
    }
}
