/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.os.Looper
import android.os.SystemClock
import org.fcitx.fcitx5.android.FcitxApplication
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.time.Duration

/** One main-looper message at the pure class's time, none left when it has none. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class MainWakeTest {

    private val looper get() = shadowOf(Looper.getMainLooper())
    private var at = NEVER
    private val ticks = mutableListOf<Long>()

    /** Each tick asks [again] ms later while it is > 0, once. */
    private var again = 0L
    private val wake = MainWake({ at }) {
        ticks += it
        at = if (again > 0) it + again else NEVER
        again = 0
    }

    private fun idle(ms: Long) = looper.idleFor(Duration.ofMillis(ms))

    private fun noneLeft() = assertEquals(Duration.ZERO, looper.nextScheduledTaskTime)

    @Test
    fun tickedOnceAtItsTimeWithTheUptime() {
        val now = SystemClock.uptimeMillis()
        at = now + 100
        wake.rewake()
        wake.rewake()
        idle(99)
        assertEquals(emptyList<Long>(), ticks)
        idle(1)
        assertEquals(listOf(now + 100), ticks)
        noneLeft()
    }

    @Test
    fun noneTakesTheMessageBack() {
        at = SystemClock.uptimeMillis() + 100
        wake.rewake()
        at = NEVER
        wake.rewake()
        noneLeft()
        idle(200)
        assertEquals(emptyList<Long>(), ticks)
    }

    @Test
    fun aLaterOrEarlierTimeMovesTheOneMessage() {
        val now = SystemClock.uptimeMillis()
        at = now + 100
        wake.rewake()
        at = now + 50
        wake.rewake()
        idle(100)
        assertEquals(listOf(now + 50), ticks)
        noneLeft()
    }

    @Test
    fun aLaterTimeTakesTheEarlierMessageBack() {
        val now = SystemClock.uptimeMillis()
        at = now + 100
        wake.rewake()
        at = now + 150
        wake.rewake()
        idle(100)
        assertEquals(emptyList<Long>(), ticks)
        idle(50)
        assertEquals(listOf(now + 150), ticks)
        noneLeft()
    }

    @Test
    fun whatATickAsksForIsWokenAfterIt() {
        val now = SystemClock.uptimeMillis()
        at = now + 10
        again = 30
        wake.rewake()
        idle(40)
        assertEquals(listOf(now + 10, now + 40), ticks)
        noneLeft()
    }

    private companion object {
        const val NEVER = Long.MAX_VALUE
    }
}
