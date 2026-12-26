/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.RustVoiceBoard.Act
import org.fcitx.fcitx5.android.engine.rs.RustVoiceBoard.Act.Talk
import org.fcitx.fcitx5.android.engine.rs.RustVoiceBoard.Slot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The door alone: what each act is called on both sides, and the numbers Kotlin keeps a copy of. The rules are `board/tests/voice_board.rs`'s. */
class RustVoiceBoardTest {
    @Test
    fun `each act is answered by its name`() {
        val b = RustVoiceBoard()
        assertEquals(listOf(Talk.START), b.down(0))
        assertEquals(RustVoiceBoard.State.PRESSED, b.state)
        assertEquals(listOf(Talk.GOES_ON), b.up(RustVoiceBoard.TAP_MS - 1))
        assertEquals(listOf(Talk.TYPE_SHOWN), b.key(3))
        assertEquals(listOf(Talk.CUT), b.key(99))
        assertEquals(listOf(Act.Key(3), Act.Key(99)), b.ended())
        b.down(0)
        b.tick(RustVoiceBoard.TAP_MS)
        assertEquals(RustVoiceBoard.State.HELD, b.state)
        assertEquals(listOf(Talk.ZONE_IN), b.moved(-72f, 400))
        assertEquals(listOf(Talk.ZONE_OUT), b.moved(0f, 400))
        assertEquals(listOf(Talk.FINISH), b.letGo())
        b.ended()
        assertEquals(listOf(Talk.START, Talk.GOES_ON), b.tapped(0))
        assertEquals(listOf(Talk.STOP_NOW), b.interrupted())
        b.ended()
        b.tapped(0)
        assertEquals(listOf(Talk.FINISH), b.quiet())
        b.ended()
        b.down(0)
        b.moved(72f, 0)
        assertEquals(listOf(Talk.DROP), b.left())
    }

    @Test
    fun `what was said is taken back and its mark replaced`() {
        val b = RustVoiceBoard()
        assertNull(b.count)
        b.began("旧")
        b.wrote("明天\n见。")
        assertEquals(3 to 5, b.count to b.units)
        assertTrue(b.mark("？", "明天\n见。"))
        assertFalse(b.mark("？", "别的。"))
        assertEquals(RustVoiceBoard.Undone(5, "旧"), b.undo("说明天\n见。"))
        assertNull(b.undo("说明天\n见。"))
        b.wrote("好")
        b.forget()
        assertNull(b.count)
    }

    @Test
    fun `the slots, their commands, the size and the place`() {
        assertEquals("，。？", RustVoiceBoard.slots("").take(3).joinToString("") { it.text })
        val raw = RustVoiceBoard.withSlot("", 0, Slot(Slot.Kind.TEXT, "收到"))
        assertEquals(Slot(Slot.Kind.TEXT, "收到"), RustVoiceBoard.slots(raw)[0])
        assertTrue(RustVoiceBoard.offered("clipboard") && RustVoiceBoard.standsAside("clipboard"))
        assertTrue(RustVoiceBoard.offered("paste") && !RustVoiceBoard.standsAside("paste"))
        assertFalse(RustVoiceBoard.offered("voice_board"))
        assertEquals(300, RustVoiceBoard.widthDp(360))
        assertEquals(0.5f to 0.88f, RustVoiceBoard.firstSpot(300f, 104f, 360f, 704f, 1f, null))
        assertEquals(0.6f to 0f, RustVoiceBoard.stepped(0.5f, 0.05f, 1, -1))
        assertTrue(shown(number = false))
        assertFalse(shown(number = true))
    }

    private fun shown(number: Boolean) =
        RustVoiceBoard.shown(on = true, aside = false, voicePack = true, textPack = true, onScreen = true, password = false, number = number)
}
