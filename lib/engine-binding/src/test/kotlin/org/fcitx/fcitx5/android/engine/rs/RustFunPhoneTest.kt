/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.voice.funasr.Tier
import org.junit.Assert.assertEquals
import org.junit.Test

class RustFunPhoneTest {

    @Test
    fun heatOrPowerSavingIsPartByPart() {
        assertEquals(Tier.STREAM, RustFunPhone.tier(1, null, false))
        assertEquals(Tier.STREAM, RustFunPhone.tier(0, Float.NaN, false))
        assertEquals(Tier.PART_BY_PART, RustFunPhone.tier(2, null, false))
        assertEquals(Tier.PART_BY_PART, RustFunPhone.tier(0, 1f, false))
        assertEquals(Tier.PART_BY_PART, RustFunPhone.tier(0, null, true))
    }

    @Test
    fun theFastestCoresAsAMask() {
        val freqs = longArrayOf(1_800_000, 0, 3_000_000, 3_000_000)
        assertEquals(0b1100L, RustFunPhone.fastestCores(freqs, -1L, 2))
        assertEquals(0L, RustFunPhone.fastestCores(freqs, 0L, 2))
    }

    @Test
    fun aPanicLeavesThePhoneCoolAndTheThreadsFree() {
        TouchLibrary.answerInTests = { error("a test's panic") }
        try {
            assertEquals(Tier.STREAM, RustFunPhone.tier(2, null, true))
            assertEquals(0L, RustFunPhone.fastestCores(longArrayOf(1, 2), -1L, 1))
        } finally {
            TouchLibrary.answerInTests = null
        }
    }
}
