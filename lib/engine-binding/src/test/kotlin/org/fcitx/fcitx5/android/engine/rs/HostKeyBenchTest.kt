// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostSetup
import org.fcitx.fcitx5.android.engine.runtime.EnginesHost
import org.fcitx.fcitx5.android.host.HostCore
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.HostEvents
import org.fcitx.fcitx5.android.host.Key
import org.fcitx.fcitx5.android.host.VirtualHostClock
import org.fcitx.fcitx5.android.host.testProfile
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * A key's whole trip on the JVM: Kotlin's [HostCore] over the JNI doors (the app before the switch) against
 * [RustHostDoor] (one call through JNA, or through the engine's JNI door as the app's; its events decoded). Timed
 * only with -Pdoor.bench=true (build/host-keys.tsv); else the script once, all committing the same.
 */
class HostKeyBenchTest {

    private val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
    private val files = HostDump(parity, parity.canonicalFile.parentFile.parentFile.parentFile)
    private val bench = System.getProperty("door.bench") == "true"

    private interface Typist {
        val committed: StringBuilder
        fun key(c: Char)
    }

    private fun kotlinHost(engines: RustEngines, clock: VirtualHostClock): Typist {
        val core = HostCore(EnginesHost(engines), clock, testProfile(), firstRun = true)
        val out = StringBuilder()
        core.events += HostEvents { if (it is HostEvent.Commit) out.append(it.text) }
        core.activate(1)
        core.setCapabilities(CAPABILITIES)
        core.focus(true)
        core.setCurrentInputMethod(InputMethodCatalog.PINYIN)
        return object : Typist {
            override val committed = out
            override fun key(c: Char) {
                core.sendKey(Key(c.code))
            }
        }
    }

    private fun rustHost(engines: RustEngines): Pair<Typist, RustHostDoor> {
        val door = RustHostDoor.open(engines, RsHostSetup(null, true, false, "HIGH", null), null).first
        door.enter { activate(it, 1) }
        door.enter { setCapabilities(it, CAPABILITIES) }
        door.enter { focus(it, true) }
        door.enter { setCurrentInputMethod(it, InputMethodCatalog.PINYIN) }
        val out = StringBuilder()
        return object : Typist {
            override val committed = out
            override fun key(c: Char) {
                for (t in door.sendKey(c.code, 0, up = false, virtual = false, timestamp = -1).told) {
                    val e = (t as? HostTold.Event)?.event
                    if (e is HostEvent.Commit) out.append(e.text)
                }
            }
        } to door
    }

    @Test
    fun aTypingScriptsKeysThroughKotlinsHostAndThroughTheRustDoor() {
        val clock = VirtualHostClock(HostDump.EPOCH)
        val engines = listOf(true, false, true).map { jni -> RustEngines(RustEngines.Parts(open = files::open, clock = clock, background = false, jni = jni)) }
        val kotlin = kotlinHost(engines[0], clock)
        val (jna, jnaDoor) = rustHost(engines[1])
        val (jni, jniDoor) = rustHost(engines[2])
        val typists = linkedMapOf("kotlin+jni" to kotlin, "rust-jna" to jna, "rust-jni" to jni)
        try {
            val runs = typists.values.associateWith { mutableListOf<Long>() }
            repeat(if (bench) ROUNDS else 1) { round ->
                // forwards then backwards: the order's own cost spread over all
                for (t in if (round % 2 == 0) typists.values else typists.values.reversed()) {
                    if (bench) repeat(WARM) { SCRIPT.forEach(t::key) }
                    val reps = if (bench) REPS else 1
                    val t0 = System.nanoTime()
                    repeat(reps) {
                        for (c in SCRIPT) {
                            clock.advance(1)
                            t.key(c)
                        }
                    }
                    runs.getValue(t) += (System.nanoTime() - t0) / (reps * SCRIPT.length)
                }
            }
            assertTrue(kotlin.committed.toString(), kotlin.committed.isNotEmpty())
            for (t in listOf(jna, jni)) assertEquals(kotlin.committed.toString(), t.committed.toString())
            if (!bench) return
            val lines = listOf("host\tkeys_per_round\tus_per_key") +
                typists.map { (name, t) -> "$name\t${REPS * SCRIPT.length}\t${runs.getValue(t).sorted()[ROUNDS / 2] / 1000.0}" }
            File("build").mkdirs()
            File("build/host-keys.tsv").writeText(lines.joinToString("\n", postfix = "\n"))
            println(lines.joinToString("\n"))
        } finally {
            jnaDoor.close()
            jniDoor.close()
            engines.forEach(RustEngines::close)
        }
    }

    private companion object {
        // pinyin spelled, a space taking the first candidate
        const val SCRIPT = "nihaoshijie wohenhao jintiantianqi "
        const val CAPABILITIES = 34L
        const val ROUNDS = 7
        const val WARM = 20
        const val REPS = 100
    }
}
