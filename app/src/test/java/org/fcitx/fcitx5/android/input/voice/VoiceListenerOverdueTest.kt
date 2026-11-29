/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertEquals
import org.junit.Test

class VoiceListenerOverdueTest {

    @Test
    fun theTalksWorkAndReleaseSayWhoGivesUp() {
        fun row(why: String, worked: Boolean, released: Boolean, talkSays: Boolean, want: Boolean?, asked: Int) = why to {
            var askedNow = 0
            val got = funOverdue(worked, released) {
                askedNow++
                talkSays
            }
            assertEquals(why, want to asked, got to askedNow)
        }
        assertRows(
            row("the microphone stuck before the release: the session's own give-up, the talk not asked", worked = false, released = false, talkSays = true, want = null, asked = 0),
            row("released, not overdue: the talk's clock says", worked = false, released = true, talkSays = false, want = false, asked = 1),
            row("released, overdue: the talk's clock says", worked = false, released = true, talkSays = true, want = true, asked = 1),
            row("its work ended: over, released or not", worked = true, released = false, talkSays = false, want = true, asked = 0),
        )
    }
}
