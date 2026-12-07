/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.EnginesFixture
import org.fcitx.fcitx5.android.engine.runtime.EnginesHost
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 笔画 under a hardware Caps Lock, as the host sends it: a capital is the app's, never a stroke. */
class HostCoreStrokeCapsLockTest : EnginesFixture() {

    private fun core(): Pair<HostCore, MutableList<HostEvent>> {
        val clock = VirtualHostClock(epochMillis = 1_800_000_000_000)
        val core = HostCore(EnginesHost(engines(null, clock)), clock, testProfile(), firstRun = true)
        core.setInputMethods(listOf(InputMethodCatalog.STROKE))
        core.activate(1)
        core.setCapabilities(Capability.PREEDIT)
        core.focus(true)
        return core to core.log()
    }

    private fun preedit(log: List<HostEvent>) = log.filterIsInstance<HostEvent.InputPanel>().lastOrNull()?.preedit?.toString().orEmpty()

    @Test
    fun aCapitalIsTheAppsWhileIdleAndEndsTheStrokesWhileTyping() {
        val (core, log) = core()
        assertFalse(core.sendKey(Key('H'.code, KeyStates.CAPS_LOCK)))
        assertEquals("", preedit(log))
        assertTrue(log.none { it is HostEvent.Commit })
        // typing: it ends the input as any other letter does, the first candidate in
        "zphzsh".forEach { assertTrue(core.sendKey(Key(it.code))) }
        assertTrue(preedit(log).isNotEmpty())
        assertFalse(core.sendKey(Key('H'.code, KeyStates.CAPS_LOCK)))
        assertEquals("好", log.filterIsInstance<HostEvent.Commit>().single().text)
        assertEquals("", preedit(log))
    }
}
