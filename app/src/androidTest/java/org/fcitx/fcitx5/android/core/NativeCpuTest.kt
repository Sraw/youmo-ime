/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.os.Build
import android.util.Log
import org.fcitx.fcitx5.android.device.DeviceProfile
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The thread's mask and the SDOT trial on this device's cores; which CPU is tried is the device profile's rule table. */
class NativeCpuTest {

    private val arm64 = System.getProperty("os.arch") == "aarch64"
    private val cpu = NativeCpu.loaded!!

    /** [block] with the thread's mask restored after, as the next test runs on this thread. */
    private fun <T> keepingMask(block: (Long) -> T): T {
        val mask = cpu.affinityGet()
        try {
            return block(mask)
        } finally {
            assertEquals(0L, cpu.affinitySet(mask))
        }
    }

    private fun cores(mask: Long) = (0 until Long.SIZE_BITS).filter { mask and (1L shl it) != 0L }

    @Test
    fun theSelfTestPassesOnEachCoreAndSaysWhenItRanElsewhere() = keepingMask { mask ->
        if (!arm64) {
            assertArrayEquals(longArrayOf(0, 0), cpu.hwcaps())
            assertEquals(CpuNative.SDOT_FAILED, cpu.sdotSelfTest(0))
            return@keepingMask
        }
        // SDOT on a CPU without it is SIGILL: nothing to run on such a phone
        if (cpu.hwcaps()[0] and DeviceProfile.HWCAP_ASIMDDP == 0L) return@keepingMask
        val cores = cores(mask)
        for (c in cores) {
            assertEquals("pinned to $c", 0L, cpu.affinitySet(1L shl c))
            assertEquals("core $c", CpuNative.SDOT_PASSED, cpu.sdotSelfTest(c))
            // as a kernel isolating the core would leave it: the thread on another
            val other = cores.firstOrNull { it != c } ?: continue
            assertEquals("asked for $other on $c", CpuNative.SDOT_ELSEWHERE, cpu.sdotSelfTest(other))
        }
    }

    @Test
    fun theMaskIsSetReadAndRefused() = keepingMask { mask ->
        val cores = cores(mask)
        assertTrue("mask ${mask.toString(2)}", cores.isNotEmpty())
        val last = cores.last()
        assertEquals(0L, cpu.affinitySet(1L shl last))
        assertEquals(1L shl last, cpu.affinityGet())
        // no core: EINVAL, and the thread stays where it was
        assertEquals(-1L, cpu.affinitySet(0))
        assertEquals(1L shl last, cpu.affinityGet())
        assertEquals(0L, cpu.affinitySet(mask))
        assertEquals(mask, cpu.affinityGet())
    }

    /** What a pinned section costs a key: the mask read, set to the big cores, set back. */
    @Test
    fun pinningAKeyCostsMicroseconds() = keepingMask { mask ->
        val target = 1L shl cores(mask).last()
        val rounds = 10_000
        val nanos = LongArray(rounds)
        for (i in 0 until rounds) {
            val start = System.nanoTime()
            val before = cpu.affinityGet()
            cpu.affinitySet(target)
            cpu.affinitySet(before)
            nanos[i] = System.nanoTime() - start
        }
        nanos.sort()
        val p50 = nanos[rounds / 2] / 1000.0
        val p99 = nanos[rounds * 99 / 100] / 1000.0
        Log.i(TAG, "affinity get + set + set, $rounds rounds: p50 $p50 µs, p99 $p99 µs")
        val limit = if (emulator) EMULATOR_PIN_P99_MICROS else PIN_P99_MICROS
        assertTrue("p99 $p99 µs", p99 < limit)
    }

    private companion object {
        const val TAG = "NativeCpuTest"
    }
}

private const val PIN_P99_MICROS = 50.0

// an emulator's vCPUs are unpinned and preempted by the host: a gross regression alone, the phone holds the 50
private const val EMULATOR_PIN_P99_MICROS = 1000.0

private val emulator = Build.HARDWARE in setOf("ranchu", "goldfish") || Build.FINGERPRINT.startsWith("generic")
