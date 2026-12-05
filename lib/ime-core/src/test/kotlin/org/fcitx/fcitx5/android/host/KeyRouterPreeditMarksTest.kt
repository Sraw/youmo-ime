/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.TextFormatFlag
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.junit.Assert.assertEquals
import org.junit.Test

/** The preedit's places read other than as typed reach the panel as [TextFormatFlag.Corrected] pieces. */
class KeyRouterPreeditMarksTest {

    private class Engine(val preedit: String, val marks: List<IntRange>) : EngineHost {
        override fun event(im: String, event: Int, arg: Int, learning: Boolean, payload: Action?): Snapshot =
            if (event == EngineEvent.CHAR) Snapshot("", preedit, listOf("谢谢"), 0, false, false, handled = true, predicting = false, preeditMarks = marks)
            else Snapshot("", "", emptyList(), 0, false, false, handled = false, predicting = false)
        override fun candidates(im: String, from: Int, count: Int) = listOf(Choice("谢谢"))
        override fun offers(im: String, index: Int) = emptySet<Offer>()
        override fun settings(settings: EngineSettings) = Unit
    }

    private fun shown(preedit: String, marks: List<IntRange>, capabilities: Long = Capability.COMMIT_STRING_WITH_CURSOR): HostEvent.InputPanel {
        val core = HostCore(Engine(preedit, marks), VirtualHostClock(), testProfile("D"), firstRun = true).also {
            it.activate(1)
            it.setCapabilities(capabilities)
            it.focus(true)
        }
        val log = mutableListOf<HostEvent>().also { l -> core.events += HostEvents { l += it } }
        core.sendKey(Key('x'.code))
        return log.filterIsInstance<HostEvent.InputPanel>().last()
    }

    @Test
    @Uat("PY-183")
    fun eachMarkedPlaceIsAPieceOfItsOwn() {
        val p = shown("xie xie", listOf(0..2)).preedit
        assertEquals(listOf("xie", " xie"), p.strings.toList())
        assertEquals(listOf(TextFormatFlag.Corrected.flag, 0), p.flags.toList())
        val two = shown("ni hao ma", listOf(3..5, 7..8)).preedit
        assertEquals(listOf("ni ", "hao", " ", "ma"), two.strings.toList())
        assertEquals(listOf(0, TextFormatFlag.Corrected.flag, 0, TextFormatFlag.Corrected.flag), two.flags.toList())
    }

    @Test
    fun noMarkOrABadOneLeavesItWhole() {
        assertEquals(listOf("xie xie"), shown("xie xie", emptyList()).preedit.strings.toList())
        // past the end, or before one already taken: dropped
        val p = shown("xie xie", listOf(4..6, 2..3, 6..9)).preedit
        assertEquals(listOf("xie ", "xie"), p.strings.toList())
        assertEquals(listOf(0, TextFormatFlag.Corrected.flag), p.flags.toList())
    }
}
