/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.device.CorePin
import org.fcitx.fcitx5.android.engine.platform.Clock
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmClock
import org.fcitx.fcitx5.android.engine.rs.ffi.EngineException
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.rs.RustEngines
import org.fcitx.fcitx5.android.engine.rs.RustHostDoor
import org.fcitx.fcitx5.android.engine.runtime.EnginesHost
import org.fcitx.fcitx5.android.host.EngineHost
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.until
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File
import java.util.concurrent.CompletableFuture

/** [KotlinHost] over the Rust host where its door fails: opening, closing, refusing; and quick input's hooks. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class RustHostSeamTest {

    private lateinit var home: File
    private lateinit var fcitx: KotlinHost
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
    private val events = HostLog<HostEvent>()
    private val closed = ArrayList<Boolean>()
    private val habits = AppPrefs.getInstance().internal.useHabits
    private var habitsWere = true

    // no data: the host opens, each input method's engine fails as it is typed on
    private inner class Side(clock: Clock, pin: CorePin = CorePin.NONE) : KotlinHost.EngineSide {
        val engines by lazy(LazyThreadSafetyMode.NONE) { RustEngines(RustEngines.Parts(open = { Opened.Missing(it) }, clock = clock, background = false, pin = pin)) }
        override val host: EngineHost by lazy(LazyThreadSafetyMode.NONE) { EnginesHost(engines) }
        override fun doors() = engines
        override fun data() = HostConfig(File(home, "data"), writable = true)
        override fun config() = HostConfig(File(home, "config"), writable = true)
        override fun start() = Unit
        override fun close(waits: Boolean) {
            closed += waits
            engines.close()
        }
    }

    private fun start(clock: Clock = JvmClock, pin: CorePin = CorePin.NONE): Side {
        val side = Side(clock, pin)
        fcitx = startedHost(side, firstRun = false) { host -> scope.launch { host.eventFlow.collect(events::add) } }
        return side
    }

    // what the host types through, read as stop() reads it
    private fun seam(): HostSeam? = KotlinHost::class.java.getDeclaredField("core").apply { isAccessible = true }.get(fcitx) as HostSeam?

    @Before
    fun setUp() {
        home = File(appContext.filesDir, "rust-host-seam").apply { deleteRecursively() }
        habitsWere = habits.getValue()
    }

    @After
    fun tearDown() {
        fcitx.stop()
        scope.cancel()
        home.deleteRecursively()
        habits.setValue(habitsWere)
    }

    @Test
    fun aHostWhoseCloseThrowsStillClosesTheEngine() {
        start()
        val door = (seam() as HostSeam.Rust).door
        // off the host's thread its close refuses: the host's close in stop then throws too (the binding's object let go)
        assertTrue(runCatching { door.close() }.isFailure)
        fcitx.stop()
        assertEquals(1, closed.size)
        fcitx = startedHost(Side(JvmClock), firstRun = false) // tearDown stops this one
    }

    @Test
    fun aHostOpenedWhoseLaterTellingFailsStaysTheHost() {
        val failing = object : Clock by JvmClock {
            var thrown = false
            override fun uptimeMillis(): Long {
                if (!thrown && Thread.currentThread().stackTrace.any { it.methodName == "setPlatformFacts" }) {
                    thrown = true
                    error("the clock stopped")
                }
                return JvmClock.uptimeMillis()
            }
        }
        start(failing)
        assertTrue(failing.thrown)
        // not the empty seam of a host that did not open, which lists none
        assertTrue(runBlocking { fcitx.enabledIme() }.isNotEmpty())
        assertTrue(seam() is HostSeam.Rust)
    }

    @Test
    fun theEntriesThatMayDecodeRunWithinTheEnginesPinAndTheOthersDoNot() {
        var runs = 0
        start(
            pin = object : CorePin {
                override fun <T> run(block: () -> T): T {
                    runs++
                    return block()
                }
            },
        )
        val seam = seam() as HostSeam.Rust
        val onHost = KotlinHost::class.java.getDeclaredField("dispatcher").apply { isAccessible = true }.get(fcitx) as CoroutineDispatcher
        fun pins(call: HostSeam.Rust.() -> Unit): Boolean = runBlocking(onHost) {
            val before = runs
            seam.call()
            runs > before
        }
        val pinned = linkedMapOf(
            "sendKey" to pins { sendKey('a'.code, 0, up = false, virtual = false, timestamp = -1, payload = null) },
            "select" to pins { select(0, null) },
            "commitCode" to pins { commitCode() },
            "moveCursor" to pins { moveCursor(0) },
            "offsetCandidatePage" to pins { offsetCandidatePage(1) },
            "triggerCandidateAction" to pins { triggerCandidateAction(0, 0, "") },
            "actOnCandidate" to pins { actOnCandidate(0, 0, "") },
            "release" to pins { sendKey('a'.code, 0, up = true, virtual = false, timestamp = -1, payload = null) },
            "reset" to pins { reset(false) },
            "focus" to pins { focus(true) },
            "setCandidatePagingMode" to pins { setCandidatePagingMode(0) },
            "statusArea" to pins { statusArea() },
        )
        val decoding = setOf("sendKey", "select", "commitCode", "moveCursor", "offsetCandidatePage", "triggerCandidateAction", "actOnCandidate")
        assertEquals(pinned.mapValues { it.key in decoding }, pinned)
    }

    @Test
    fun theDoorRefusingIsAnsweredAsTheEmptySeamAnswersNotThrown() {
        start()
        // off the host's thread every door refuses
        val seam = HostSeam.Rust((seam() as HostSeam.Rust).door, "默认") { it.answer }
        val answers = CompletableFuture.supplyAsync {
            listOf(
                seam.sendKey('a'.code, 0, up = false, virtual = false, timestamp = -1, payload = null),
                seam.select(0, null),
                seam.candidates(0, 5),
                seam.currentInputMethod(),
                seam.enabled(),
                seam.isEmpty(),
            )
        }.get()
        assertEquals(listOf(false, false, emptyList<Any>(), "", emptyList<Any>(), true), answers)
    }

    @Test
    fun theDoorRefusingAReloadIsLoggedNotThrownAtHostApisCaller() {
        // the door's reloads refuse as a reentered host does; thrown, they would reach the life-cycle scope and end the process
        val refusing = object : Clock by JvmClock {
            var armed = false
            val refused = ArrayList<String>()
            override fun uptimeMillis(): Long {
                val at = Thread.currentThread().stackTrace.firstOrNull { it.className == RustHostDoor::class.java.name && it.methodName in RELOADS }
                if (armed && at != null) {
                    refused += at.methodName
                    throw EngineException.Reentry()
                }
                return JvmClock.uptimeMillis()
            }
        }
        start(refusing)
        // reloadEngine tells the host only once the app's engine is made, as at the first key: on the host's thread, its own
        val onHost = KotlinHost::class.java.getDeclaredField("dispatcher").apply { isAccessible = true }.get(fcitx) as CoroutineDispatcher
        runBlocking(onHost) { fcitx.bridge.engines }
        refusing.armed = true
        try {
            runBlocking {
                fcitx.reloadEngine()
                fcitx.reloadConfig()
            }
        } finally {
            runBlocking(onHost) { fcitx.bridge.close() }
        }
        assertEquals(RELOADS, refusing.refused)
        assertTrue(seam() is HostSeam.Rust)
    }

    @Test
    fun quickInputOpenedFromTheToolbarListsTheUsersOwnAsTheSettingNowSays() {
        habits.setValue(true)
        start()
        runBlocking {
            fcitx.activate(1, "org.example.app")
            fcitx.focus(true)
        }
        fun listed() = events.list().mapNotNull {
            when (it) {
                is HostEvent.Candidates -> it.total
                is HostEvent.Paged -> it.candidates.size
                else -> null
            }
        }
        fun shown(): Int {
            events.clear()
            runBlocking { fcitx.triggerQuickPhrase() }
            until("quick input's list", state = { events.list() }) { listed().isNotEmpty() }
            val listed = listed().last()
            runBlocking { fcitx.reset(false) }
            return listed
        }
        // ＋添加 listed where the user's own are
        assertTrue(shown() > 0)
        habits.setValue(false)
        assertEquals(0, shown())
        assertFalse(habits.getValue())
    }

    private companion object {
        // the door's entries reloadEngine and reloadConfig go through, in that order
        val RELOADS = listOf("setPlatformFacts", "reload")
    }
}
