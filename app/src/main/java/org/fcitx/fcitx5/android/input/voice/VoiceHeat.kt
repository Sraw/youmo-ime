/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import org.fcitx.fcitx5.android.engine.rs.RustFunPhone
import org.fcitx.fcitx5.android.input.voice.funasr.Tier

/**
 * What says the phone is hot, for the enhanced voice's tier: the thermal status (API 29), its forecast (API 30), power
 * saving. [headroom]: PowerManager's by default, null before API 30, which has none.
 */
class VoiceHeat(private val power: PowerManager, private val headroom: () -> Float? = { headroom(power) }) {

    /** [headroom]: null where there is none, NaN when asked too often. */
    class Reading(val status: Int, val headroom: Float?, val powerSave: Boolean) {
        val tier: Tier get() = RustFunPhone.tier(status, headroom, powerSave)
    }

    fun read(headroom: Float? = headroom()) = Reading(
        power.currentThermalStatus,
        headroom,
        power.isPowerSaveMode,
    )

    /** [changed] on the main thread at once, on each status change and every [POLL_MS] (the headroom has no listener), till closed. */
    fun watch(changed: (Reading) -> Unit): AutoCloseable {
        val main = Handler(Looper.getMainLooper())
        // the headroom read only by the poll: asked again within a second (the listener is told at once on adding) it is NaN
        var last: Reading? = null
        val listener = PowerManager.OnThermalStatusChangedListener { changed(read(last?.headroom).also { last = it }) }
        val poll = object : Runnable {
            override fun run() {
                changed(read().also { last = it })
                main.postDelayed(this, POLL_MS)
            }
        }
        power.addThermalStatusListener(listener)
        main.post(poll)
        return AutoCloseable {
            // closed off the main thread, a poll under way there would post itself again after a removal here
            main.post { main.removeCallbacks(poll) }
            power.removeThermalStatusListener(listener)
        }
    }

    private companion object {
        fun headroom(power: PowerManager) =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) power.getThermalHeadroom(FORECAST_S) else null

        const val FORECAST_S = 10
        const val POLL_MS = 10_000L
    }
}
