/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.junit.Assert.assertSame
import org.junit.Test

class FunHeatTest {

    @Test
    fun `moderate or worse, a hard throttle forecast, or power saving is heat, an unknown headroom says nothing`() {
        assertSame(Tier.STREAM, FunHeat.tier(1, null, false))
        assertSame(Tier.PART_BY_PART, FunHeat.tier(FunHeat.MODERATE, null, false))
        assertSame(Tier.STREAM, FunHeat.tier(0, Float.NaN, false))
        assertSame(Tier.STREAM, FunHeat.tier(0, 0.9f, false))
        assertSame(Tier.PART_BY_PART, FunHeat.tier(0, 1.0f, false))
        assertSame(Tier.PART_BY_PART, FunHeat.tier(0, 0.2f, true))
    }
}
