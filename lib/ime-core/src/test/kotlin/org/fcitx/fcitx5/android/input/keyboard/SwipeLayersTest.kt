/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.input.keyboard.SwipeLayers.Layer
import org.junit.Assert.assertEquals
import org.junit.Test

class SwipeLayersTest {

    @Test
    fun theChoicesTheDefaultFirstNoneRepeated() {
        assertEquals(SwipeLayers.entries.size, SwipeLayers.entries.toSet().size)
        assertEquals(SwipeLayers(Layer.Shortcut, Layer.Symbol), SwipeLayers.entries.first())
        assertEquals(SwipeLayers.Default, SwipeLayers.entries.first())
    }

    @Test
    fun theOldSettingMovesOver() {
        assertEquals(SwipeLayers(Layer.Shortcut, Layer.Symbol), SwipeLayers.fromLegacy("Down"))
        assertEquals(SwipeLayers(Layer.Symbol, Layer.Shortcut), SwipeLayers.fromLegacy("Up"))
        assertEquals(SwipeLayers(Layer.Off, Layer.Off), SwipeLayers.fromLegacy("Disabled"))
        assertEquals(SwipeLayers.Default, SwipeLayers.fromLegacy(null))
        assertEquals(SwipeLayers.Default, SwipeLayers.fromLegacy("Sideways"))
    }
}
