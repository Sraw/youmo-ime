/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import org.fcitx.fcitx5.android.input.voice.funasr.FunCalibration
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class VoiceFunCalibrationTest {

    private val prefs = ApplicationProvider.getApplicationContext<Context>().getSharedPreferences("calibration-test", Context.MODE_PRIVATE)
    private val learnt = FunCalibration.State(310.5, 61.25, 140.0, 7)

    @Test
    fun whatWasLearntComesBackForTheSamePhoneAndPackOnly() {
        val here = VoiceFunCalibration(prefs, "phone-a")
        assertEquals(FunCalibration.State.NONE, here.load(3))
        here.save(3, learnt)
        assertEquals(learnt, here.load(3))
        assertEquals("a newer pack's models are timed anew", FunCalibration.State.NONE, here.load(4))
        assertEquals("a system update is another phone", FunCalibration.State.NONE, VoiceFunCalibration(prefs, "phone-b").load(3))
    }

    @Test
    fun aTalkThatTaughtNothingKeepsWhatWasKnown() {
        val here = VoiceFunCalibration(prefs, "phone-a")
        here.save(3, learnt)
        here.save(3, FunCalibration.State.NONE)
        assertEquals(learnt, here.load(3))
    }

    @Test
    fun itIsKeptWhereVoiceWorksBeforeTheFirstUnlock() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        VoiceFunCalibration.of(context).save(1, learnt)
        assertEquals(learnt, VoiceFunCalibration.of(context).load(1))
        // contract: the file and key a phone has stored, in the device-protected storage, not the one locked till the first unlock
        fun samples(c: Context) = c.getSharedPreferences("voice_fun_calibration", Context.MODE_PRIVATE).getInt("samples", 0)
        assertEquals(learnt.samples, samples(context.createDeviceProtectedStorageContext()))
        assertEquals(0, samples(context))
    }
}
