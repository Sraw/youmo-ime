/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.app.Activity
import android.os.Looper
import android.widget.FrameLayout
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.shadows.ShadowChoreographer
import java.time.Duration

@RunWith(RobolectricTestRunner::class)
class VoiceWaveViewTest {

    // a 60 Hz screen's frames; the bars 104 × 32 dp at 2.75 px a dp
    private fun shown(): VoiceWaveView {
        ShadowChoreographer.setFrameDelay(Duration.ofMillis(FRAME_MS))
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        val wave = VoiceWaveView(activity)
        activity.setContentView(FrameLayout(activity).apply { addView(wave, FrameLayout.LayoutParams(WIDTH, HEIGHT)) })
        idle(FRAME_MS)
        return wave
    }

    private fun idle(ms: Long) = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(ms))

    @Test
    @Uat("VO-04")
    fun talkingTheBarsAreDrawnAtMostThirtyTimesASecond() {
        fun row(why: String, setActive: Int) = why to {
            val wave = shown()
            repeat(setActive) { wave.active = true }
            wave.level(0.8f)
            idle(500)
            val from = wave.redraws
            idle(1000)
            val second = wave.redraws - from
            assertTrue("$why: $second redraws in a second", second in 20..40)
        }
        assertRows(
            row("talking", setActive = 1),
            // two steppers would redraw at every vsync
            row("set active twice: one stepper", setActive = 2),
        )
    }

    @Test
    @Uat("VO-04")
    fun quietTheDotsAreNotRedrawn() {
        val wave = shown()
        wave.active = true
        wave.level(0f)
        idle(2000)
        assertEquals(0, wave.redraws)
    }

    @Test
    @Uat("VO-04")
    fun stoppedTheBarsSettleAndStop() {
        val wave = shown()
        wave.active = true
        wave.level(0.8f)
        idle(1000)
        wave.active = false
        idle(2000)
        val settled = wave.redraws
        idle(2000)
        assertEquals(settled, wave.redraws)
        assertTrue(shadowOf(Looper.getMainLooper()).isIdle)
    }

    // its first frame once more eased by a frame, not by all the time it stood still (a jump to most of the level)
    @Test
    @Uat("VO-04")
    fun talkingAgainAfterSettlingTheBarsEaseIn() {
        val wave = shown()
        wave.active = true
        wave.level(0.8f)
        idle(1000)
        wave.active = false
        idle(3000)
        assertTrue(shadowOf(Looper.getMainLooper()).isIdle)
        wave.active = true
        idle(GAP_MS)
        assertTrue("${wave.shownLevel} after the first frame", wave.shownLevel in 0.01f..0.4f)
    }

    @Test
    @Uat("VO-04")
    fun detachedWhileTalkingNothingIsLeftQueued() {
        val wave = shown()
        wave.active = true
        wave.level(0.8f)
        idle(500)
        (wave.parent as FrameLayout).removeView(wave)
        val gone = wave.redraws
        idle(1000)
        assertEquals(gone, wave.redraws)
        assertEquals(Duration.ZERO, shadowOf(Looper.getMainLooper()).nextScheduledTaskTime)
    }

    @Test
    @Uat("VO-65")
    fun loadingThePulseRunsTillTheModelsAreIn() {
        val wave = shown()
        wave.active = true
        wave.level(0f)
        wave.loading = true
        idle(500)
        val from = wave.redraws
        idle(1000)
        val second = wave.redraws - from
        assertTrue("$second redraws in a second", second in 10..40)
        wave.loading = false
        idle(500)
        val quiet = wave.redraws
        idle(1000)
        assertEquals(quiet, wave.redraws)
    }

    @Test
    @Uat("VO-65")
    fun loadingWithoutAnimationsThePulseStandsStill() {
        val wave = shown()
        wave.still = true
        wave.loading = true
        idle(500)
        val drawn = wave.redraws
        idle(1000)
        assertEquals(drawn, wave.redraws)
        assertTrue(shadowOf(Looper.getMainLooper()).isIdle)
    }

    private companion object {
        const val FRAME_MS = 16L
        // the view's step and the vsync after it, not two
        const val GAP_MS = 50L
        const val WIDTH = 286
        const val HEIGHT = 88
    }
}
