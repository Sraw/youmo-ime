/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.phrase.Chaizi
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.EnginesFixture
import org.fcitx.fcitx5.android.engine.runtime.EnginesHost
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.Snapshot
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

    private fun core(settings: EngineSettings = EngineSettings()): Pair<HostCore, MutableList<HostEvent>> {
        val engines = engines(null, clock).also { it.settings = settings }
        val core = HostCore(EnginesHost(engines), clock, testProfile(), firstRun = true)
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

    @Uat("HK-49")
    @Test
    fun luan17sHardwareShiftUStartsThePartsUnderCapsLockItIsTheApps() {
        val luan17 = EngineSettings(shuangpin = EngineSettings.LUAN17)
        val hao = checkNotNull(ShuangpinScheme.LUAN17.encode(Syllables.id("hao")))
        val (core, log) = core(luan17)
        assertTrue(core.sendKey(Key('U'.code, KeyStates.SHIFT)))
        (hao + hao).forEach { assertTrue(core.sendKey(Key(it.code))) }
        assertEquals("好", shown(log).first())
        val (locked, lockedLog) = core(luan17)
        assertFalse(locked.sendKey(Key('U'.code, KeyStates.CAPS_LOCK)))
        assertEquals("", preedit(lockedLog))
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

    // only 双拼's U is told locked: a table's capitals (a code, the context) go on as before
    @Test
    fun onlyShuangpinsUIsToldCapsLock() {
        val sent = ArrayList<Triple<String, Char, Boolean>>()
        val host = object : EngineHost {
            override fun event(im: String, event: Int, arg: Int, learning: Boolean, payload: Action?): Snapshot {
                sent += Triple(im, arg.toChar(), (payload as? Action.Key)?.capsLock == true)
                return Snapshot("", "", emptyList(), 0, false, false, handled = true, predicting = false)
            }
            override fun candidates(im: String, from: Int, count: Int) = emptyList<Choice>()
            override fun offers(im: String, index: Int) = emptySet<Offer>()
            override fun settings(settings: EngineSettings) = Unit
        }
        val core = HostCore(host, clock, testProfile(), firstRun = true)
        core.setInputMethods(listOf(InputMethodCatalog.WUBI, InputMethodCatalog.SHUANGPIN))
        core.activate(1)
        core.setCapabilities(Capability.PREEDIT)
        core.focus(true)
        for (im in listOf(InputMethodCatalog.WUBI, InputMethodCatalog.SHUANGPIN)) {
            core.setCurrentInputMethod(im)
            "UA".forEach { core.sendKey(Key(it.code, KeyStates.CAPS_LOCK)) }
        }
        assertEquals(
            listOf(
                Triple(InputMethodCatalog.WUBI, 'U', false), Triple(InputMethodCatalog.WUBI, 'A', false),
                Triple(InputMethodCatalog.SHUANGPIN, 'U', true), Triple(InputMethodCatalog.SHUANGPIN, 'A', false),
            ),
            sent.filter { it.second in "UA" },
        )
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
