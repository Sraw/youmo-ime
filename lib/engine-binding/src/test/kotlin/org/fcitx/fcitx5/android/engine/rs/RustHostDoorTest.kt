/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.device.CorePin
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.Near
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.rs.ffi.EngineException
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostSetup
import org.fcitx.fcitx5.android.engine.rs.ffi.RsModuleData
import org.fcitx.fcitx5.android.engine.rs.ffi.RsModuleFiles
import org.fcitx.fcitx5.android.engine.rs.ffi.RsModuleInputs
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.VirtualHostClock
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.io.IOException
import java.util.concurrent.atomic.AtomicInteger

/** [RustHostDoor] beyond the golden files' scripts ([HostDumpTest.rustHostTellsAsTheGoldenFilesSay]). */
class RustHostDoorTest {

    private val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
    private val files = HostDump(parity, parity.canonicalFile.parentFile.parentFile.parentFile)
    private val clock = VirtualHostClock(HostDump.EPOCH)
    private val engines = RustEngines(RustEngines.Parts(open = files::open, clock = clock, background = false))

    private fun open(engines: RustEngines = this.engines): RustHostDoor {
        val (door, told) = RustHostDoor.open(engines, RsHostSetup(null, true, false, "HIGH", null), null)
        // a first run writes the default group's profile
        assertTrue(told.toString(), told.any { it is HostTold.ProfileChanged && InputMethodCatalog.PINYIN in it.text })
        door.enter { activate(it, 1) }
        door.enter { setCapabilities(it, 34) }
        door.enter { focus(it, true) }
        return door
    }

    @Test
    fun aKeysEventsAndTheEnginesAnswerComeBackAsTheAppsTypes() {
        val door = open()
        door.enter { setCurrentInputMethod(it, InputMethodCatalog.PINYIN) }
        clock.advance(10)
        val o = door.sendKey('n'.code, 0, up = false, virtual = false, timestamp = -1)
        assertTrue(o.answer)
        val answered = o.answered!!
        assertEquals(listOf(InputMethodCatalog.PINYIN, false, true), listOf(answered.im, answered.failed, answered.typing))
        val events = o.told.filterIsInstance<HostTold.Event>().map { it.event }
        assertTrue(events.toString(), events.any { it is HostEvent.InputPanel && it.preedit.strings.joinToString("").isNotEmpty() })
        assertTrue(events.toString(), events.any { it is HostEvent.Candidates && it.candidates.isNotEmpty() })
        door.close()
        engines.close()
    }

    @Test
    fun aKeyOnAnInputMethodWhoseDataIsMissingSaysWhyAndIsCountedForTheProbe() {
        val missing = RustEngines(
            RustEngines.Parts(
                open = { if (it.endsWith("pinyin.data")) Opened.Missing(it) else files.open(it) },
                clock = clock, background = false, between = java.util.concurrent.Executor(Runnable::run),
            ),
        )
        val door = open(missing)
        door.enter { setCurrentInputMethod(it, InputMethodCatalog.PINYIN) }
        // choosing it called the engine too
        val before = missing.hostFailuresFrom(TIMEOUT_MS)!!.values.sum()
        val answered = door.sendKey('n'.code, 0, up = false, virtual = false, timestamp = -1).answered!!
        assertTrue(answered.toString(), answered.failed && answered.failure!!.javaClass == java.io.IOException::class.java)
        val failures = missing.hostFailuresFrom(TIMEOUT_MS)!!
        assertTrue("$failures", failures.keys.any { InputMethodCatalog.PINYIN in it } && failures.values.sum() > before)
        door.close()
        assertEquals(null, missing.hostFailuresFrom(TIMEOUT_MS))
        missing.close()
    }

    private companion object {
        const val TIMEOUT_MS = 5_000L
    }

    @Test
    fun theSettingsTheHostSendsBecomeTheEnginesCopy() {
        val door = open()
        door.configure("ShuangpinProfile=Xiaohe\nPageSize=7\n")
        assertEquals(listOf(EngineSettings.XIAOHE, 7), listOf(engines.settings.shuangpin, engines.settings.pageSize))
        val nine = NineKeyLetters.of(listOf("ab", "cdef"))
        door.setPlatformFacts(nine, hasWubi98 = true)
        assertEquals(listOf(EngineSettings.XIAOHE, nine), listOf(engines.settings.shuangpin, engines.settings.nineKeys))
        door.setOwnKeys(listOf("qw", "er"))
        assertEquals(listOf("qw", "er"), engines.settings.ownKeys)
        door.close()
        engines.close()
    }

    @Test
    fun keysThroughTheEnginesJniDoorAnswerAsThroughJnaAndAClosedOneRefuses() {
        val viaJni = RustEngines(RustEngines.Parts(open = files::open, clock = clock, background = false, jni = true))
        val doors = listOf(open(), open(viaJni))
        val outs = doors.map { d ->
            d.enter { setCurrentInputMethod(it, InputMethodCatalog.PINYIN) }
            val typed = "nihao shijie".map { c -> d.sendKey(c.code, 0, up = false, virtual = c == ' ', timestamp = -1).copy(settings = null) }
            // a release with a real timestamp and a key with a touch payload: swapped up/virtual flags, a lost timestamp or payload differ
            val touch = Touch(0.4f, 0.6f, 30f, 40f, listOf(Near('m', 0.2f, 0.1f, 1f, 1f, true)))
            typed + d.sendKey('a'.code, 0, up = true, virtual = false, timestamp = 1234).copy(settings = null) +
                d.sendKey('n'.code, 0, up = false, virtual = false, timestamp = 1240, payload = Action.Key('n', at = 0.5f, touch = touch)).copy(settings = null)
        }
        assertEquals(outs[0], outs[1])
        assertTrue(outs[1].toString(), outs[1].any { o -> o.told.any { (it as? HostTold.Event)?.event is HostEvent.Commit } })
        doors.forEach(RustHostDoor::close)
        assertThrows(EngineException.Closed::class.java) { doors[1].sendKey('a'.code, 0, up = false, virtual = false, timestamp = -1) }
        engines.close()
        viaJni.close()
    }

    @Test
    fun keysRetypingAndPicksRunWithinThePinAndReleasesAndTheHostsOtherEntriesDoNot() {
        var depth = 0
        var runs = 0
        val pin = object : CorePin {
            override fun <T> run(block: () -> T): T {
                depth++
                runs++
                try {
                    return block()
                } finally {
                    depth--
                }
            }
        }
        for (jni in listOf(false, true)) {
            val pinned = RustEngines(RustEngines.Parts(open = files::open, clock = clock, background = false, jni = jni, pin = pin))
            val door = open(pinned)
            door.enter { setCurrentInputMethod(it, InputMethodCatalog.PINYIN) }
            assertEquals("jni $jni: opening and choosing pinned", 0, runs)
            "nihao".forEach { c ->
                val before = runs
                door.sendKey(c.code, 0, up = false, virtual = false, timestamp = -1)
                assertTrue("jni $jni: $c unpinned", runs > before)
            }
            val released = runs
            door.sendKey('o'.code, 0, up = true, virtual = false, timestamp = -1)
            assertEquals("jni $jni: a release pinned", released, runs)
            val asked = runs
            assertTrue(door.candidates(0, 5).isNotEmpty())
            assertEquals("jni $jni: a question pinned", asked, runs)
            val (typing, _) = door.clearTyped(null)
            val cleared = runs
            door.retype(checkNotNull(typing) { "jni $jni: nothing to type again" }, null)
            assertTrue("jni $jni: typing again unpinned", runs > cleared)
            val retyped = runs
            val o = door.enterPinned { select(it, 0, "") }
            assertTrue("jni $jni: the pick unpinned", runs > retyped)
            assertTrue(o.toString(), o.told.any { (it as? HostTold.Event)?.event is HostEvent.Commit })
            assertEquals(0, depth)
            door.close()
            pinned.close()
            runs = 0
        }
        engines.close()
    }

    @Test
    fun aCloseThatThrowsStillLetsTheHostGo() {
        val viaJni = RustEngines(RustEngines.Parts(open = files::open, clock = clock, background = false, jni = true))
        val door = open(viaJni)
        // off the host's thread the host's close refuses
        val threw = java.util.concurrent.CompletableFuture.supplyAsync { runCatching { door.close() }.exceptionOrNull() }.get()
        assertTrue("$threw", threw is EngineException)
        // the binding's object and the JNI door's count let go all the same
        assertThrows(IllegalStateException::class.java) { door.isEmpty() }
        assertThrows(EngineException.Closed::class.java) { door.sendKey('a'.code, 0, up = false, virtual = false, timestamp = -1) }
        viaJni.close()
    }

    @Test
    fun aClosedDoorRefusesAndTheEnginesCloseAfter() {
        val door = open()
        door.close()
        // the binding's object is gone with it, not only the host inside
        assertThrows(IllegalStateException::class.java) { door.tick() }
        assertFalse(engines.settings.ownKeys != null)
        engines.close()
    }

    // the app's data, counting its reads; [fails]: each read throws, as an asset that cannot be read
    private class Data(private val pkg: File, private val fails: Boolean) : RsModuleData {
        val reads = AtomicInteger()
        override fun converter(): ByteArray? = null
        override fun charSelectData(): ByteArray {
            reads.incrementAndGet()
            if (fails) throw IOException("unreadable")
            return File(pkg, "unicode/charselectdata").readBytes()
        }
    }

    @Test
    fun theModulesDataIsReadAtItsFirstUseOnceAndAReadThatThrowsLeavesUnicodeOffNotTheHostDown() {
        val pkg = File(parity.canonicalFile.parentFile.parentFile.parentFile, "app/src/main/host-assets/pkgdata")
        for (fails in listOf(false, true)) {
            val engines = RustEngines(RustEngines.Parts(open = files::open, clock = clock, background = false))
            val data = Data(pkg, fails)
            val read = RsModuleFiles(File(pkg, "punctuation/punc.mb.zh_CN").readText(), true, false, false, emptyList(), emptyList(), emptyList(), emptyList())
            val (door, _) = RustHostDoor.open(engines, RsHostSetup(null, true, false, "HIGH", null), RsModuleInputs(read, data, background = false))
            door.enter { activate(it, 1) }
            door.enter { setCapabilities(it, 34) }
            door.enter { focus(it, true) }
            assertEquals("fails $fails: not read at the opening", 0, data.reads.get())
            repeat(2) {
                door.enter { triggerUnicode(it) }
                // off, the keys would go to pinyin
                if (!fails) "4e9a".forEach { c -> door.sendKey(c.code, 0, up = false, virtual = false, timestamp = -1) }
                assertEquals("fails $fails", if (fails) emptyList() else listOf("亚"), door.candidates(0, 1).map { c -> c.text })
                door.enter { reset(it, false) }
            }
            assertEquals("fails $fails: read once", 1, data.reads.get())
            assertTrue("fails $fails: the host still answers", door.sendKey('n'.code, 0, up = false, virtual = false, timestamp = -1).answer)
            door.close()
            engines.close()
        }
    }
}
