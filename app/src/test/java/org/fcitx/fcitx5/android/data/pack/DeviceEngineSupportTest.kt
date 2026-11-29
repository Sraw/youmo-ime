/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.pack.EngineSupport
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.Refusal.Unsupported.Reason
import org.junit.Assert.assertEquals
import org.junit.Test

class DeviceEngineSupportTest {

    private val gib = 1L shl 30

    @Test
    fun onlyTheEnhancedEngineAsksForTheCpuAndMemory() {
        val asked = ArrayList<String>()
        fun support(missing: Int?, memory: Long) = DeviceEngineSupport({ asked += "cpu"; missing }, { asked += "mem"; memory })
        fun row(why: String, missing: Int?, memory: Long, want: Reason?) =
            why to { assertEquals(why, want, support(missing, memory).refusal(EngineSupport.FUN)) }
        assertRows(
            row("8 GiB, every CPU feature: runs", 0, 8 * gib, null),
            row("a 6 GB phone as it reports itself: runs", 0, 5 * gib + gib / 2, null),
            row("just 5 GiB: runs", 0, 5 * gib, null),
            row("a byte under 5 GiB: MEMORY", 0, 5 * gib - 1, Reason.MEMORY),
            row("a CPU feature missing: CPU", 1, 8 * gib, Reason.CPU),
            row("the library not loading, this APK's doing and not the CPU's: RUNTIME", null, 8 * gib, Reason.RUNTIME),
            row("the library missing before the memory low: RUNTIME", null, 3 * gib, Reason.RUNTIME),
            row("a CPU feature missing before the memory low: CPU", 4, 3 * gib, Reason.CPU),
        )
        asked.clear()
        for (engine in listOf(PackKind.VOICE.engine, PackKind.TEXT.engine)) assertEquals(null, support(1, 0).refusal(engine))
        // nothing loaded nor asked of the phone for the packs every phone runs
        assertEquals(emptyList<String>(), asked)
    }
}
