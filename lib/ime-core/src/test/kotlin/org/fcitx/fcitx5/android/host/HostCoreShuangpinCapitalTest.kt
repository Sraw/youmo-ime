/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.phrase.Chaizi
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.EnginesFixture
import org.fcitx.fcitx5.android.engine.runtime.EnginesHost
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 双拼's capital U through the host: the hardware Shift+U and the screen's ⇧U alike, Caps Lock's the app's. */
class HostCoreShuangpinCapitalTest : EnginesFixture() {

    init {
        chaizi = Chaizi.format(mapOf("niuniuniu" to listOf("你"), "haohao" to listOf("好"))).toByteArray()
    }

    private val clock = VirtualHostClock(epochMillis = 1_800_000_000_000)

    private fun core(): Pair<HostCore, MutableList<HostEvent>> {
        val core = HostCore(EnginesHost(Engines(::load, null, warmUps = inPlace, clock = clock)), clock, testProfile(), firstRun = true)
        core.setInputMethods(listOf(InputMethodCatalog.SHUANGPIN))
        core.activate(1)
        core.setCapabilities(Capability.PREEDIT)
        core.focus(true)
        return core to core.log()
    }

    private fun preedit(log: List<HostEvent>) = log.filterIsInstance<HostEvent.InputPanel>().lastOrNull()?.preedit?.toString().orEmpty()

    private fun shown(log: List<HostEvent>) = log.filterIsInstance<HostEvent.Candidates>().lastOrNull()?.candidates?.map { it.text }.orEmpty()

    @Uat("SP-86")
    @Test
    fun hardwareShiftUStartsTheParts() {
        val (core, log) = core()
        assertTrue(core.sendKey(Key('U'.code, KeyStates.SHIFT)))
        "hkhk".forEach { assertTrue(core.sendKey(Key(it.code))) }
        assertEquals("U hao hao", preedit(log))
        assertEquals("好", shown(log).first())
    }

    @Uat("SP-80")
    @Test
    fun theScreensShiftOrLongPressUStartsThem() {
        for (states in listOf(KeyStates.VIRTUAL or KeyStates.SHIFT, KeyStates.VIRTUAL)) {
            val (core, log) = core()
            assertTrue(core.sendKey(Key('U'.code, states), virtual = true))
            "nqnqnq".forEach { core.sendKey(Key(it.code, KeyStates.VIRTUAL), virtual = true) }
            assertEquals("你", shown(log).first())
        }
    }

    @Uat("SP-85")
    @Test
    fun underCapsLockUIsTheApps() {
        for ((states, virtual) in listOf(KeyStates.CAPS_LOCK to false, (KeyStates.VIRTUAL or KeyStates.CAPS_LOCK) to true)) {
            val (core, log) = core()
            assertFalse(core.sendKey(Key('U'.code, states), virtual = virtual))
            assertEquals("", preedit(log))
            // the next key is 双拼's again
            "ni".forEach { core.sendKey(Key(it.code)) }
            assertEquals("ni", preedit(log))
        }
    }
}
