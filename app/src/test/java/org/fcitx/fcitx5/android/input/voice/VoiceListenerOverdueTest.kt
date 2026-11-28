/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class VoiceListenerOverdueTest {

    private var asked = 0
    private fun talk(answer: Boolean): () -> Boolean = {
        asked++
        answer
    }

    @Test
    fun `the microphone stuck before the release - the session's own give-up, the talk not asked`() {
        assertNull(funOverdue(worked = false, released = false, overdue = talk(true)))
        assertEquals(0, asked)
    }

    @Test
    fun `released - the talk's clock says`() {
        assertEquals(false, funOverdue(worked = false, released = true, overdue = talk(false)))
        assertEquals(true, funOverdue(worked = false, released = true, overdue = talk(true)))
        assertEquals(2, asked)
    }

    @Test
    fun `its work ended - over, released or not`() {
        assertEquals(true, funOverdue(worked = true, released = false, overdue = talk(false)))
        assertEquals(0, asked)
    }
}
