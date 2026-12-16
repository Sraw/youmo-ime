/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.platform

import org.fcitx.fcitx5.android.engine.platform.jvm.JvmClock
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Calendar

class ClockTest {

    @Test
    fun theDevicesClockIsTheSystems() {
        val before = System.currentTimeMillis()
        val now = JvmClock.now()
        assertTrue(now >= before && now <= System.currentTimeMillis())
        assertEquals(Calendar.getInstance().timeZone, JvmClock.calendar().timeZone)
        val up = JvmClock.uptimeMillis()
        assertTrue(JvmClock.uptimeMillis() >= up)
    }
}
