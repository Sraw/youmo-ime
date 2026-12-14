/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.Library
import com.sun.jna.Native
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.glide.GlideReading
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.pinyin.Near
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.platform.Clock
import org.fcitx.fcitx5.android.engine.rs.ffi.EngineException
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel
import org.fcitx.fcitx5.android.engine.session.Action
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

/**
 * [JniDoor]: the doors it carries answer as JNA's on the same data, their errors too; and the boundary's cost of
 * each, JNA's against JNI's, written to `build/door-boundary.tsv` with -Pdoor.bench=true (this machine's numbers, not the phone's).
 */
class JniDoorTest {

    private val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
    private val files = File(parity, "engine/files")

    private interface LibC : Library {
        fun open(path: String, flags: Int): Int
    }

    private fun opened(path: String): Opened {
        val file = if (path == InputMethodCatalog.PINYIN_DATA) File(parity, "fixture.data") else File(files, path)
        if (!file.isFile) return Opened.Missing("no $path")
        val fd = libc.open(file.path, 0)
        if (fd < 0) return Opened.Missing("$path did not open")
        return Opened.Region(fd, 0u, file.length().toULong())
    }

    private fun rust(dir: File, jni: Boolean) =
        RustEngines(RustEngines.Parts(open = ::opened, userDir = dir, clock = CLOCK, background = false, jni = jni)).also { it.settings = SETTINGS }

    private inline fun twoEngines(block: (jna: RustEngines, jni: RustEngines) -> Unit) {
        val dirs = List(2) { Files.createTempDirectory("jni-door").toFile() }
        try {
            val jna = rust(dirs[0], jni = false)
            val jni = rust(dirs[1], jni = true)
            try {
                block(jna, jni)
            } finally {
                for (e in listOf(jna, jni)) {
                    e.close()
                    assertTrue(e.awaitWrites(5_000))
                }
            }
        } finally {
            dirs.forEach { it.deleteRecursively() }
        }
    }

    @Test
    fun theDoorsItCarriesAnswerAsJnasAndThrowAsTheyThrow() = twoEngines { jna, jni ->
        for (e in listOf(jna, jni)) e.make(PINYIN)
        for (c in "nihao") assertEquals(jna.onEvent(PINYIN, EngineEvent.CHAR, c.code), jni.onEvent(PINYIN, EngineEvent.CHAR, c.code))
        val page = jna.candidates(PINYIN, 0, 10)
        assertTrue(page.isNotEmpty())
        assertEquals(page, jni.candidates(PINYIN, 0, 10))
        for (i in page.indices) assertEquals(jna.offers(PINYIN, i), jni.offers(PINYIN, i))
        assertEquals(jna.inkEnded, jni.inkEnded)
        assertNull(jni.tableKeyboard(PINYIN))
        assertEquals(jna.withheld("臺"), jni.withheld("臺"))
        for (e in listOf(jna, jni)) e.blockWord("臺", "tai")
        val forms = listOf("臺", "風", "", "\uD83D")
        assertEquals(listOf(true, false, false, false), jni.withheldOf(forms).toList())
        assertEquals(jna.withheldOf(forms).toList(), jni.withheldOf(forms).toList())
        assertEquals(0, jni.withheldOf(emptyList()).size)
        assertEquals(jna.onEvent(PINYIN, EngineEvent.PICK, 1), jni.onEvent(PINYIN, EngineEvent.PICK, 1))
        // as what a key learned is the same, the next is
        for (c in "nihao") assertEquals(jna.onEvent(PINYIN, EngineEvent.CHAR, c.code), jni.onEvent(PINYIN, EngineEvent.CHAR, c.code))
        assertEquals(jna.candidates(PINYIN, 0, 10), jni.candidates(PINYIN, 0, 10))
        assertTrue(jna.doorStats.calls > 0uL && jni.doorStats.calls > 0uL)
        var offThread: Throwable? = null
        Thread { offThread = runCatching { jni.candidates(PINYIN, 0, 1) }.exceptionOrNull() }.apply { start(); join() }
        assertTrue("$offThread", offThread?.cause is EngineException.OffThread)
    }

    // the encodings written by hand: an action's payload, a table's keyboard, an error's class
    @Test
    fun aKeysPayloadATablesKeyboardAndAnErrorCrossAsJnasDo() = twoEngines { jna, jni ->
        for (e in listOf(jna, jni)) e.make(PINYIN)
        val touch = Touch(0.4f, 0.6f, 30f, 40f, listOf(Near('m', 0.2f, 0.1f, 1f, 1f, true)))
        assertEquals(jna.onEvent(PINYIN, EngineEvent.CHAR, 'n'.code, payload = Action.Key('n', at = 0.5f, touch = touch)), jni.onEvent(PINYIN, EngineEvent.CHAR, 'n'.code, payload = Action.Key('n', at = 0.5f, touch = touch)))
        val glide = Action.Glide(Glide(floatArrayOf(1f, 2f, 3f, 4f), GlideLayout(listOf('n' to (5.5f to 2.5f), 'i' to (7.5f to 0.5f))), shift = false), listOf(GlideReading("ni", "你", 1.5f, "ni")))
        assertEquals(jna.onEvent(PINYIN, EngineEvent.CHAR, Keyboard.GLIDE, payload = glide), jni.onEvent(PINYIN, EngineEvent.CHAR, Keyboard.GLIDE, payload = glide))
        assertEquals(jna.candidates(PINYIN, 0, 10), jni.candidates(PINYIN, 0, 10))
        for (e in listOf(jna, jni)) e.make(WUBI)
        val keyboard = jni.tableKeyboard(WUBI)
        assertNotNull(keyboard)
        assertEquals(jna.tableKeyboard(WUBI), keyboard)
        // closed: the error's bytes read back as JNA's exception
        for (e in listOf(jna, jni)) e.close()
        val thrown = listOf(jna, jni).map { e -> runCatching { e.candidates(PINYIN, 0, 1) }.exceptionOrNull() }
        assertTrue("$thrown", thrown.all { it?.cause is EngineException.Closed })
        assertEquals(thrown[0]?.javaClass, thrown[1]?.javaClass)
        assertEquals(thrown[0]?.cause?.javaClass, thrown[1]?.cause?.javaClass)
    }

    // the app's other doors on JNI: a commit's context, a glide, ink and a table's keys
    @Test
    fun aContextAGlideInkAndTableKeysCrossAsJnasDo() = twoEngines { jna, jni ->
        fun <T> same(call: (RustEngines) -> T) {
            val (a, b) = listOf(jna, jni).map { e -> runCatching { call(e) } }
            assertEquals(a.getOrNull(), b.getOrNull())
            assertEquals(a.exceptionOrNull()?.cause?.javaClass, b.exceptionOrNull()?.cause?.javaClass)
        }
        same { it.make(PINYIN) }
        same { it.context(PINYIN, "我们", learning = true, started = true, after = "世界") }
        same { it.context(PINYIN, "你好", learning = false, cleared = true, selected = true, said = true) }
        for (c in "ni") same { it.onEvent(PINYIN, EngineEvent.CHAR, c.code) }
        same { it.candidates(PINYIN, 0, 10) }
        val glide = Glide(floatArrayOf(5.5f, 2.5f, 6.5f, 1.5f, 7.5f, 0.5f), GlideLayout(listOf('n' to (5.5f to 2.5f), 'i' to (7.5f to 0.5f))), shift = false)
        // a reading has no equals of its own
        same { e -> e.glide(PINYIN, glide)?.let { g -> g.glide to g.readings?.map { listOf(it.keys, it.word, it.score, it.pinyin) } } }
        val ink = Action.Ink(1, InkReading(listOf("一", "二"), doubleArrayOf(0.5, 0.25)))
        same { it.ink(ink, shown = false, im = PINYIN) }
        same { it.inkSent(ink, PINYIN) }
        same { it.inkEnded }
        same { it.make(ERBI) }
        same { it.onEvent(ERBI, EngineEvent.CHAR, 'a'.code) }
        assertTrue(jni.tableKeys(ERBI).isNotEmpty())
        same { it.tableKeys(ERBI) }
        same { it.make("no-such-input-method") }
        for (e in listOf(jna, jni)) e.close()
        same { it.context(PINYIN, "") }
        same { it.make(PINYIN) }
    }

    // RustEngines.awaitWrites releases on its caller's thread: a call in flight on the engine's keeps the count
    @Test
    fun aReleaseDuringACallFreesTheHandleOnlyAsTheCallEnds() {
        val freed = ArrayList<Long>()
        val door = JniDoor(42L) { synchronized(freed) { freed += it } }
        val inside = CountDownLatch(1)
        val go = CountDownLatch(1)
        val call = thread {
            door.lentFor { h ->
                assertEquals(42L, h)
                inside.countDown()
                go.await()
            }
        }
        assertTrue(inside.await(5, TimeUnit.SECONDS))
        door.release()
        assertEquals("a call in flight: not freed", emptyList<Long>(), synchronized(freed) { freed.toList() })
        go.countDown()
        call.join(5_000)
        assertFalse(call.isAlive)
        assertEquals(listOf(42L), freed)
        door.release()
        assertEquals("released once", listOf(42L), freed)
        assertThrows(IllegalStateException::class.java) { door.lentFor { } }
        // none in flight: freed at the release
        val idle = ArrayList<Long>()
        JniDoor(7L) { idle += it }.release()
        assertEquals(listOf(7L), idle)
    }

    // timed only with -Pdoor.bench=true (the phone's numbers are EngineDoorBenchmark's); else a few calls, each counted once
    private val bench = System.getProperty("door.bench") == "true"
    private val rounds = if (bench) ROUNDS else 2
    private val warm = if (bench) WARM else 1
    private val calls = if (bench) CALLS else 3

    @Test
    fun theBoundaryCostsOfJnaAndJniPerDoor() = twoEngines { jna, jni ->
        for (e in listOf(jna, jni)) {
            e.make(PINYIN)
            for (c in "nihao") e.onEvent(PINYIN, EngineEvent.CHAR, c.code)
        }
        // a key and back again: the state the next call sees is the same
        var odd = false
        val doors = linkedMapOf<String, (RustEngines) -> Unit>(
            "onEvent" to { e ->
                odd = !odd
                if (odd) e.onEvent(PINYIN, EngineEvent.BACKSPACE, 0) else e.onEvent(PINYIN, EngineEvent.CHAR, 'o'.code)
            },
            "candidates(0,10)" to { e -> e.candidates(PINYIN, 0, 10) },
            "candidates(0,50)" to { e -> e.candidates(PINYIN, 0, 50) },
            "offers" to { e -> e.offers(PINYIN, 1) },
            "inkEnded" to { e -> e.inkEnded },
            "tableKeyboard" to { e -> e.tableKeyboard(PINYIN) },
            "withheld" to { e -> e.withheld("臺") },
        )
        val lines = mutableListOf("door\tpath\tcalls\ttotal_ns\tcore_ns\tboundary_ns")
        for ((name, call) in doors) {
            val runs = mapOf(jna to mutableListOf<LongArray>(), jni to mutableListOf())
            repeat(rounds) { round ->
                // A B B A: the order's own cost spread over both
                val order = if (round % 2 == 0) listOf(jna, jni) else listOf(jni, jna)
                for (e in order) {
                    repeat(warm) { call(e) }
                    val before = e.doorStats
                    val t0 = System.nanoTime()
                    repeat(calls) { call(e) }
                    val total = System.nanoTime() - t0
                    val after = e.doorStats
                    val crossed = (after.calls - before.calls).toLong()
                    if (round > 0) runs.getValue(e).add(longArrayOf(total, (after.coreNanos - before.coreNanos).toLong(), crossed))
                }
            }
            for ((e, path) in listOf(jna to "jna", jni to "jni")) {
                val rows = runs.getValue(e)
                assertTrue("one door call a call", rows.all { it[2] == calls.toLong() })
                val total = rows.map { it[0] / calls }.sorted()[rows.size / 2]
                val core = rows.map { it[1] / calls }.sorted()[rows.size / 2]
                val boundary = rows.map { (it[0] - it[1]) / calls }.sorted()[rows.size / 2]
                lines += "$name\t$path\t$calls\t$total\t$core\t$boundary"
            }
        }
        if (!bench) return@twoEngines
        File("build").mkdirs()
        File("build/door-boundary.tsv").writeText(lines.joinToString("\n", postfix = "\n"))
        println(lines.joinToString("\n"))
    }

    private companion object {
        const val PINYIN = InputMethodCatalog.PINYIN
        const val WUBI = InputMethodCatalog.WUBI
        const val ERBI = InputMethodCatalog.ERBI
        const val ROUNDS = 7
        const val WARM = 200
        const val CALLS = 2_000
        val SETTINGS = EngineSettings(modelLevel = ModelLevel.LOW)
        val libc: LibC = Native.load("c", LibC::class.java)
        val CLOCK = object : Clock {
            override fun now() = 1_765_000_000_000L
            override fun offset(at: Long) = 8 * 3_600_000
            override fun uptimeMillis() = 1000L
        }
    }
}
