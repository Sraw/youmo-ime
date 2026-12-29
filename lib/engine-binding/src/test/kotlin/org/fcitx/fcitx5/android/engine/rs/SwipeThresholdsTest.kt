/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertEquals
import org.junit.Test

class SwipeThresholdsTest {
    @Test
    fun scaledByTheScreen() {
        for (density in listOf(1f, 1.5f, 2.625f, 2.75f, 3.5f)) {
            assertEquals(SwipeThresholds(36f * density, 800f * density, 10f * density, 28f * density), SwipeThresholds.of(density))
        }
    }
}
