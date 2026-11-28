/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.content.Context
import android.content.SharedPreferences
import android.os.Build
import androidx.core.content.edit
import org.fcitx.fcitx5.android.input.voice.funasr.FunCalibration

/**
 * How fast Fun-ASR runs here, as the talks taught it ([FunCalibration.State]), kept for one device and pack version:
 * a restored backup's from another phone, or a pack of other models, starts again from nothing.
 */
class VoiceFunCalibration(private val prefs: SharedPreferences, private val device: String = Build.FINGERPRINT) {

    fun load(version: Int): FunCalibration.State {
        if (prefs.getString(FOR, null) != key(version)) return FunCalibration.State.NONE
        return FunCalibration.State(
            double(TICK_MS_0), double(TICK_MS_PER_S), double(WHOLE_MS_PER_S), prefs.getInt(SAMPLES, 0),
        )
    }

    fun save(version: Int, state: FunCalibration.State) {
        // nothing learnt: what was known stays
        if (state.samples <= 0) return
        prefs.edit {
            putString(FOR, key(version))
            putLong(TICK_MS_0, state.tickMs0.toRawBits())
            putLong(TICK_MS_PER_S, state.tickMsPerS.toRawBits())
            putLong(WHOLE_MS_PER_S, state.wholeMsPerS.toRawBits())
            putInt(SAMPLES, state.samples)
        }
    }

    private fun key(version: Int) = "$device|v$version"

    private fun double(name: String) = Double.fromBits(prefs.getLong(name, 0L))

    companion object {
        private const val PREFS = "voice_fun_calibration"
        private const val FOR = "for"
        private const val TICK_MS_0 = "tick_ms_0"
        private const val TICK_MS_PER_S = "tick_ms_per_s"
        private const val WHOLE_MS_PER_S = "whole_ms_per_s"
        private const val SAMPLES = "samples"

        // device-protected, as the packs: voice works before the first unlock too
        fun of(context: Context) =
            VoiceFunCalibration(context.createDeviceProtectedStorageContext().getSharedPreferences(PREFS, Context.MODE_PRIVATE))
    }
}
