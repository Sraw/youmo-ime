/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostSetup
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPlatformFacts
import org.fcitx.fcitx5.android.engine.rs.ffi.RustEngine
import org.fcitx.fcitx5.android.engine.rs.ffi.Time
import org.fcitx.fcitx5.android.engine.rs.ffi.openHost
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.host.VirtualHostClock
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.File

/** The settings the Rust host sends the engine itself, and the app's copy of them that its own changes start from. */
class HostSettingsTest {

    private val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
    private val files = HostDump(parity, parity.canonicalFile.parentFile.parentFile.parentFile)
    private val clock = VirtualHostClock(HostDump.EPOCH)
    private val engines = RustEngines(RustEngines.Parts(open = files::open, clock = clock, background = false))
    private val host = openHost(engines.rust as RustEngine, time(), RsHostSetup(null, true, false, "HIGH", null), null).host

    private fun time() = Time(clock.now(), clock.uptimeMillis(), 0)

    @After
    fun close() {
        host.closeHost()
        host.destroy()
        engines.close()
    }

    @Test
    fun theHostsSettingsAreKeptNotSentAgainAndTheAppsChangesStartFromThem() {
        val nine = NineKeyLetters.of(listOf("ab", "cdef"))
        assertNull(host.setPlatformFacts(time(), RsPlatformFacts(rsNineKeys(nine), hasWubi98 = false)).settings)
        val sent = host.configure(time(), "ShuangpinProfile=Xiaohe\nWubiVersion=98\nPageSize=7\n").settings!!
        val calls = engines.doorStats.calls
        engines.adopt(sent)
        assertEquals("kept, not sent again", calls, engines.doorStats.calls)
        val kept = engines.settings
        assertEquals(listOf(EngineSettings.XIAOHE, 7, false, nine), listOf(kept.shuangpin, kept.pageSize, kept.wubi98, kept.nineKeys))
        engines.adopt(sent)
        assertEquals("the same settings leave the one held", true, kept === engines.settings)

        // EngineBridge.syncOwnKeys's copy: the host's scheme and the platform's nine keys stay
        engines.settings = engines.settings.copy(ownKeys = listOf("qw", "er"))
        assertEquals(sent.copy(ownKeys = listOf("qw", "er")), rsSettings(engines.settings))

        // the nine keys told anew (EngineBridge.reload's): the host sends what it chose last, with them
        val own = host.setOwnKeys(time(), listOf("qw", "er")).settings!!
        engines.adopt(own)
        val resent = host.setPlatformFacts(time(), RsPlatformFacts(rsNineKeys(NineKeyLetters.STANDARD), hasWubi98 = true)).settings!!
        engines.adopt(resent)
        val after = engines.settings
        assertEquals(listOf(EngineSettings.XIAOHE, 7, true, NineKeyLetters.STANDARD, listOf("qw", "er")), listOf(after.shuangpin, after.pageSize, after.wubi98, after.nineKeys, after.ownKeys))
        assertFalse(host.sendKey(time(), 'n'.code, 0, false, false, -1, null).settings != null)
    }
}
