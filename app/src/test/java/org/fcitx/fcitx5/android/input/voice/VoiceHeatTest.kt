/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.content.Context
import android.os.Build
import android.os.Looper
import android.os.PowerManager
import androidx.test.core.app.ApplicationProvider
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.input.voice.funasr.Tier
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.time.Duration

/** Runs at SDK 29 (no headroom) and 35 (robolectric.properties). */
@RunWith(RobolectricTestRunner::class)
class VoiceHeatTest {

    private val power = ApplicationProvider.getApplicationContext<Context>().getSystemService(PowerManager::class.java)

    @Test
    fun theReadingGoesThroughFunHeat() {
        fun row(why: String, status: Int, headroom: Float?, powerSave: Boolean, want: Tier) =
            why to { assertEquals(why, want, VoiceHeat.Reading(status, headroom, powerSave).tier) }
        assertRows(
            row("cool", PowerManager.THERMAL_STATUS_NONE, 0.3f, false, Tier.STREAM),
            row("moderate", PowerManager.THERMAL_STATUS_MODERATE, null, false, Tier.PART_BY_PART),
            row("headroom at severe's before the status says so", PowerManager.THERMAL_STATUS_NONE, 1f, false, Tier.PART_BY_PART),
            row("asked too often: the status alone", PowerManager.THERMAL_STATUS_NONE, Float.NaN, false, Tier.STREAM),
            row("battery saver", PowerManager.THERMAL_STATUS_NONE, null, true, Tier.PART_BY_PART),
        )
    }

    @Test
    fun theStatusIsReadOnEveryVersionTheHeadroomFrom30() {
        shadowOf(power).setCurrentThermalStatus(PowerManager.THERMAL_STATUS_SEVERE)
        shadowOf(power).setIsPowerSaveMode(true)
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
            val reading = VoiceHeat(power).read()
            assertNull("API 29 has no headroom", reading.headroom)
            assertEquals(PowerManager.THERMAL_STATUS_SEVERE, reading.status)
            assertTrue(reading.powerSave)
        } else {
            assertEquals(0.7f, VoiceHeat(power) { 0.7f }.read().headroom)
        }
    }

    @Test
    fun itIsToldAtOnceOnAChangeAndEveryTenSecondsTillClosed() {
        val seen = mutableListOf<Int>()
        val heat = VoiceHeat(power) { Float.NaN }
        val watch = heat.watch { seen += it.status }
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(listOf(PowerManager.THERMAL_STATUS_NONE), seen)
        // the shadow tells the listeners as the platform does
        shadowOf(power).setCurrentThermalStatus(PowerManager.THERMAL_STATUS_MODERATE)
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(10))
        assertEquals(listOf(PowerManager.THERMAL_STATUS_NONE, PowerManager.THERMAL_STATUS_MODERATE, PowerManager.THERMAL_STATUS_MODERATE), seen)
        watch.close()
        assertTrue(shadowOf(power).thermalStatusListeners.isEmpty())
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(30))
        assertEquals(3, seen.size)
    }

    // as the talk's thread closes it with a poll under way on the main one
    @Test
    fun closedDuringAPollItDoesNotPollOn() {
        var polls = 0
        lateinit var watch: AutoCloseable
        watch = VoiceHeat(power) { Float.NaN }.watch {
            polls++
            watch.close()
        }
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(30))
        assertEquals(1, polls)
    }

    @Test
    fun theHeadroomIsAskedOnlyByThePollAStatusChangeKeepsItsLast() {
        var asked = 0
        val headrooms = mutableListOf<Float?>()
        val watch = VoiceHeat(power) { 0.5f + asked++ }.watch { headrooms += it.headroom }
        shadowOf(Looper.getMainLooper()).idle()
        shadowOf(power).setCurrentThermalStatus(PowerManager.THERMAL_STATUS_MODERATE)
        shadowOf(Looper.getMainLooper()).idle()
        watch.close()
        assertEquals(1, asked)
        assertEquals(listOf<Float?>(0.5f, 0.5f), headrooms)
    }
}
