/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

/** Whether the phone is too hot to tick, from what PowerManager tells; read again at each talk's start and as it changes. */
object FunHeat {
    /** PowerManager.THERMAL_STATUS_MODERATE. */
    const val MODERATE = 2

    /**
     * [status]: getCurrentThermalStatus(); [headroom]: getThermalHeadroom (API 30), null below it, NaN when asked too
     * often or unknown, which says nothing; at 1 the phone is forecast to throttle hard.
     */
    fun tier(status: Int, headroom: Float?, powerSave: Boolean): Tier {
        val forecast = headroom != null && !headroom.isNaN() && headroom >= SEVERE_HEADROOM
        return if (status >= MODERATE || forecast || powerSave) Tier.PART_BY_PART else Tier.STREAM
    }

    private const val SEVERE_HEADROOM = 1f
}
