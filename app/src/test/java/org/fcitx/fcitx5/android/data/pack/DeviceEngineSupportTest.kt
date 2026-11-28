/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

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
        val rows = listOf(
            Triple(0, 8 * gib, null),
            // a 6 GB phone as it reports itself
            Triple(0, 5 * gib + gib / 2, null),
            Triple(0, 5 * gib, null),
            Triple(0, 5 * gib - 1, Reason.MEMORY),
            Triple(1, 8 * gib, Reason.CPU),
            // the library not loading: this APK's doing, not the CPU's
            Triple(null, 8 * gib, Reason.RUNTIME),
            Triple(null, 3 * gib, Reason.RUNTIME),
            Triple(4, 3 * gib, Reason.CPU),
        )
        for ((missing, memory, reason) in rows) assertEquals("$missing $memory", reason, support(missing, memory).refusal(EngineSupport.FUN))
        asked.clear()
        for (engine in listOf(PackKind.VOICE.engine, PackKind.TEXT.engine)) assertEquals(null, support(1, 0).refusal(engine))
        // nothing loaded nor asked of the phone for the packs every phone runs
        assertEquals(emptyList<String>(), asked)
    }
}
