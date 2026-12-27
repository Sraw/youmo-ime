/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.funCores
import org.fcitx.fcitx5.android.engine.rs.ffi.funHeat
import org.fcitx.fcitx5.android.input.voice.funasr.Tier

/** What the enhanced voice makes of the phone; no talk runs where the library did not load. A panic in either ends no talk: as cool, and not bound. */
object RustFunPhone {
    /**
     * [status]: getCurrentThermalStatus(); [headroom]: getThermalHeadroom (API 30), null below it, NaN when asked too
     * often or unknown, which says nothing; at 1 the phone is forecast to throttle hard.
     */
    fun tier(status: Int, headroom: Float?, powerSave: Boolean): Tier =
        if (unlessPanicked(false) { TouchLibrary.loaded && funHeat(status, headroom, powerSave) }) Tier.PART_BY_PART else Tier.STREAM

    /** The [n] fastest of the [allowed] cores by [maxFreqs] (kHz, by core number; 0 unknown), as a mask; 0: not bound. */
    fun fastestCores(maxFreqs: LongArray, allowed: Long, n: Int): Long =
        unlessPanicked(0L) { if (TouchLibrary.loaded) funCores(maxFreqs.asList(), allowed, n.toUInt()) else 0L }
}
