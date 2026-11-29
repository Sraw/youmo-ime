/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.input.bar.ToolbarConfig
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class VoiceStartTest {

    @Test
    fun theTwoWaysToStartATalk() {
        assertEquals(VoiceStart.HOLD_OR_MIC, VoiceStart.of(holdTalks = true, micOnBar = true))
        assertEquals(VoiceStart.HOLD, VoiceStart.of(holdTalks = true, micOnBar = false))
        assertEquals(VoiceStart.MIC, VoiceStart.of(holdTalks = false, micOnBar = true))
        assertEquals(VoiceStart.NEITHER, VoiceStart.of(holdTalks = false, micOnBar = false))
    }

    @Test
    fun theMicrophoneIsOnTheBarWhereverItIsTicked() {
        assertTrue("the default bar has it at the right", VoiceStart.micOnBar(ToolbarConfig.parse("")))
        assertTrue("on the toolbar", VoiceStart.micOnBar(ToolbarConfig.parse("voice,undo,|,hide")))
        assertFalse("unticked", VoiceStart.micOnBar(ToolbarConfig.parse("undo,|,emoji,-voice,hide")))
        assertFalse("not in the list: put in hidden", VoiceStart.micOnBar(ToolbarConfig.parse("undo,|,hide")))
    }
}
