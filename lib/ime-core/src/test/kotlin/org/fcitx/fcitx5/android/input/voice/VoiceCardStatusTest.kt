/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.input.voice.VoiceCardStatus.Line
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class VoiceCardStatusTest {

    @Test
    fun `models already in - preparing, then listening with the cue as the microphone comes on`() {
        val s = VoiceCardStatus<String>()
        assertEquals(Line.PREPARING, s.line)
        assertTrue(s.micOn())
        assertEquals(Line.LISTENING, s.line)
        assertFalse(s.loads)
    }

    @Test
    fun `models read in - loading till they are in, the microphone on or not, and only then the cue`() {
        val micFirst = VoiceCardStatus<String>()
        micFirst.loading()
        assertEquals(Line.LOADING, micFirst.line)
        assertTrue(micFirst.loads)
        assertFalse("never told to talk before the models are in", micFirst.micOn())
        assertEquals(Line.LOADING, micFirst.line)
        assertTrue(micFirst.loaded())
        assertEquals(Line.LISTENING, micFirst.line)
        assertFalse(micFirst.loads)

        val loadedFirst = VoiceCardStatus<String>()
        loadedFirst.loading()
        assertFalse(loadedFirst.loaded())
        assertEquals(Line.PREPARING, loadedFirst.line)
        assertTrue(loadedFirst.micOn())
        assertFalse("once a talk", loadedFirst.micOn())
    }

    @Test
    fun `a silent microphone is told while loading, till it comes on`() {
        val s = VoiceCardStatus<String>()
        s.loading()
        s.silent()
        assertEquals(Line.SILENT, s.line)
        s.micOn()
        assertEquals(Line.LOADING, s.line)
    }

    @Test
    fun `a notice stays over the rest, the cancel zone over it, and the cue waits out the zone`() {
        val s = VoiceCardStatus<String>()
        s.notice("hot")
        assertEquals(Line.NOTICE, s.line)
        assertFalse(s.zone(cancel = true))
        assertFalse(s.micOn())
        assertEquals(Line.CANCEL, s.line)
        assertTrue(s.zone(cancel = false))
        assertEquals(Line.NOTICE, s.line)
        assertEquals("hot", s.notice)
        s.silent()
        assertEquals(Line.NOTICE, s.line)
    }
}
