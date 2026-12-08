/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.os.Looper
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.ENGLISH
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineRemaking
import org.fcitx.fcitx5.android.engine.runtime.EngineUnavailable
import org.fcitx.fcitx5.android.engine.runtime.EngineUnavailableException
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.until
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger

/** An engine that broke opening: remade by a host restart, twice a process, then none (the keyboard told). */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class EngineBridgeRemakeTest {

    private val maker = EngineBridge.engineMaker
    private val restart = RustEngineSetup.restart
    private val bridge = EngineBridge()
    private val said = ArrayList<String>()

    // what a RustEngines that panicked opening is to the bridge: broken, answering the data-free doors
    private var sound = false

    // false: found broken only at its first door that fails, as RustEngines caches it
    private var brokenAtOnce = true
    private var closeThrows = false
    private fun broken(): EngineDoors = object : EngineDoors by EngineUnavailable(IllegalStateException("the engine panicked opening")) {
        override var broken = brokenAtOnce

        // what RustEngines throws at a typing or words door once broken
        private fun remaking(): Nothing {
            broken = true
            throw EngineRemaking(IllegalStateException("the engine panicked opening"))
        }

        override fun onEvent(im: String, event: Int, arg: Int, learning: Boolean, payload: Action?) = remaking()

        override fun userWordCounts() = remaking()

        override fun close() = if (closeThrows) error("a broken engine's close") else Unit
    }

    @Before
    fun setUp() {
        TestShelves.use()
        RustEngineSetup.remakesAfresh()
        // restartFcitx only counts a restart under it
        HostDaemon.testConnection = { error("no connection here") }
        EngineBridge.engineMaker = { if (sound) maker(it) else broken() }
        EngineNotices.forgetToldOnce()
        EngineNotices.sayer = EngineNotices.Sayer { message, _ -> said += message; true }
    }

    @After
    fun tearDown() {
        remakeDone()
        bridge.close()
        EngineBridge.engineMaker = maker
        RustEngineSetup.restart = restart
        HostDaemon.testConnection = null
        HostDaemon.testRestarted = true
        bridge.engines
        bridge.close()
        RustEngineSetup.remakesAfresh()
        EngineNotices.sayer = null
        EngineNotices.forgetToldOnce()
    }

    private fun remakeDone() = until("the remake thread done") { Thread.getAllStackTraces().keys.none { it.name == "engine-remake" } }

    private fun key(im: String = PINYIN) = bridge.answer(im) { bridge.engines.onEvent(im, EngineEvent.CHAR, 'n'.code) }

    @Test
    @Uat("LC-41")
    fun aBrokenEngineIsRemadeByOneRestart() {
        val before = HostDaemon.restarts.value
        val first = bridge.engines
        assertTrue(first.broken)
        assertTrue(EngineBridge.engineDown)
        // waiting for the restart: a door nothing catches answers
        first.voiceEditsEnd()
        // a key loses itself alone: no input method latched, nothing said of reinstalling
        assertThrows(EngineRemaking::class.java) { key() }
        assertFalse(PINYIN in bridge.unloadable)
        assertSame("queued once", first, bridge.engines)
        until("the restart") { HostDaemon.restarts.value == before + 1 }
        remakeDone()
        assertEquals(1, RustEngineSetup.remakes)
        assertEquals(before + 1, HostDaemon.restarts.value)
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(emptyList<String>(), said)
        sound = true
        bridge.close()
        assertFalse("the restart's next engine says anew", EngineBridge.engineDown)
        assertFalse(bridge.engines.broken)
        assertFalse(EngineBridge.engineDown)
    }

    @Test
    @Uat("LC-41")
    fun pastTwoRestartsThereIsNoEngineAndTheKeyboardSaysSo() {
        val before = HostDaemon.restarts.value
        repeat(2) { n ->
            assertTrue(bridge.engines.broken)
            until("restart ${n + 1}") { HostDaemon.restarts.value == before + n + 1 }
            remakeDone()
            bridge.close()
        }
        // its close failing is logged: the keyboard is told all the same
        closeThrows = true
        assertTrue(bridge.engines is EngineUnavailable)
        assertEquals(2, RustEngineSetup.remakes)
        assertEquals("no third", before + 2, HostDaemon.restarts.value)
        assertNotNull(EngineBridge.loadFailed)
        assertTrue(EngineBridge.engineDown)
        assertThrows(EngineUnavailableException::class.java) { key() }
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(listOf(appContext.getString(R.string.engine_failed_to_load)), said)
    }

    // a page's door the first to fail: the pages say no engine though no key has passed the getter since
    @Test
    @Uat("LC-41")
    fun anEngineFoundBrokenAtAPageDoorIsDownForThePages() {
        brokenAtOnce = false
        val e = bridge.engines
        assertFalse(EngineBridge.engineDown)
        assertThrows(EngineRemaking::class.java) { e.userWordCounts() }
        assertTrue(EngineBridge.engineDown)
    }

    // a second bridge made its engine before the first one's close
    @Test
    @Uat("LC-41")
    fun anOldBridgesCloseLeavesTheNewEngine() {
        brokenAtOnce = false
        val old = EngineBridge()
        old.engines
        val e = bridge.engines
        old.close()
        assertThrows(EngineRemaking::class.java) { e.userWordCounts() }
        assertTrue(EngineBridge.engineDown)
    }

    // the newer engine not loaded: nothing broken to read, so only down says it, and the old close must leave it
    @Test
    @Uat("LC-41")
    fun anOldBridgesCloseLeavesTheNewEngineDown() {
        brokenAtOnce = false
        val old = EngineBridge()
        old.engines
        EngineBridge.engineMaker = { throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") }
        assertTrue(bridge.engines is EngineUnavailable)
        old.close()
        assertTrue(EngineBridge.engineDown)
    }

    // restartFcitx false: the host restarted, the new one still starting after the wait
    @Test
    fun aRestartWhoseHostStaysStartingIsCounted() {
        HostDaemon.testRestarted = false
        bridge.engines
        remakeDone()
        assertEquals(1, RustEngineSetup.remakes)
    }

    // no restart (a host that never finished starting): not spent, and queued again at the next door
    @Test
    fun aRestartThatDidNotHappenIsNotCountedAndQueuedAgain() {
        val asked = AtomicInteger()
        RustEngineSetup.restart = { asked.incrementAndGet() }
        bridge.engines
        remakeDone()
        assertEquals(0, RustEngineSetup.remakes)
        bridge.engines
        remakeDone()
        assertEquals(2, asked.get())
        assertEquals(0, RustEngineSetup.remakes)
    }

    // a panic at a door of a sound engine: that key alone, no restart, nothing said
    @Test
    fun aDoorPanicDropsOnlyThatKey() {
        var panics = 1
        EngineBridge.engineMaker = { b ->
            val k = maker(b)
            object : EngineDoors by k {
                override fun onEvent(im: String, event: Int, arg: Int, learning: Boolean, payload: Action?) =
                    if (panics-- > 0) throw IllegalStateException("the engine panicked") else k.onEvent(im, event, arg, learning, payload)
            }
        }
        // English's: the test pack has no pinyin
        assertThrows(IllegalStateException::class.java) { key(ENGLISH) }
        assertFalse(ENGLISH in bridge.unloadable)
        assertNotNull(key(ENGLISH))
        assertEquals(0, RustEngineSetup.remakes)
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(emptyList<String>(), said)
    }

    // a real stop and start: the engine made after it is told the settings the broken one was
    @Test
    fun theEngineMadeByTheRestartHasTheSettingsBefore() {
        phoneStorage()
        val internal = AppPrefs.getInstance().internal
        internal.firstRun.setValue(false)
        internal.schemeSettled.setValue(true)
        val conf = File(checkNotNull(HostConfigDir.settle().dir), EngineOptions.PATH)
        conf.parentFile!!.mkdirs()
        conf.writeText("ShuangpinProfile=MS\n")
        val made = CopyOnWriteArrayList<EngineDoors>()
        lateinit var host: KotlinHost
        try {
            host = KotlinHost(appContext)
            EngineBridge.engineMaker = { b ->
                val k = maker(b)
                (if (made.isEmpty()) object : EngineDoors by k { override val broken = true } else k).also { made += it }
            }
            RustEngineSetup.restart = {
                // as restartFcitx: a host still starting is waited for first
                until("the host started") { host.isReady }
                host.stop()
                host.start()
            }
            host.start()
            until("remade", { made.size }) { made.size == 2 && host.isReady }
            remakeDone()
            until("told the settings", { made[1].settings }) { made[1].settings.shuangpin == "MS" }
            // no host opens on the broken one (keys handed back till the restart): it is told nothing
            assertEquals("Ziranma", made[0].settings.shuangpin)
        } finally {
            host.stop()
            conf.delete()
        }
    }
}
